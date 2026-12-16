use super::*;
use crate::cutter::tool::{Cutter, ToolProfile};
use crate::setup::frame::{Axis, Orientation};

const SAMPLE: &str = r#"
version = 5
tolerance = 0.02

[tools.rough-6-flat]
kind = "flat"
diameter = 6.0
number = 1
rpm = 16000
comment = "6mm flat, carbide"

[tools.finish-4-ball]
kind = "ball"
diameter = 4.0
number = 2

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
margin = [2.0, 2.0, 1.0]

[[setup]]
name = "top"

[[setup.place]]
layout = "block"

[[setup.operation]]
name = "rough"
strategy = "pocket-clearing"
tool = "rough-6-flat"
boundary = { margin = 1.0 }
heights = { clearance = { ref = "stock-top", offset = 8.0 }, bottom = { ref = "model-bottom" } }
passes = { stepdown = 2.0, stepover = 3.0, feed = 1800.0, stock_to_leave = { radial = 0.5, axial = 0.2 } }
linking = { retract_feed = 1800.0, plunge_feed = 400.0 }

[[setup.operation]]
name = "finish"
strategy = "parallel"
tool = "finish-4-ball"
angle = 90.0
passes = { stepover = 0.4, feed = 2400.0 }

[[output]]
name = "masso"
machine = "masso"

[[output.setup]]
name = "top"
wcs = 54

[machines.masso]
"#;

fn sample() -> Job {
    toml::from_str(SAMPLE).unwrap()
}

#[test]
fn parses_a_complete_job() {
    let j = sample();
    assert_eq!(j.tolerance, 0.02);
    assert_eq!(j.tools.len(), 2);
    assert_eq!(j.setups.len(), 1);
    assert_eq!(j.setups[0].operations.len(), 2);
    j.validate().unwrap();
}

#[test]
fn defaults_fill_in_what_is_omitted() {
    let minimal = r#"
version = 5
[tools.t]
kind = "ball"
diameter = 6.0
[[model]]
name = "m"
path = "m.step"
[[layout]]
name = "l"
[[layout.part]]
model = "m"
[[layout.stock]]
name = "s"
kind = "around-models"
[[setup]]
name = "top"
[[setup.place]]
layout = "l"
[[setup.operation]]
name = "finish"
strategy = "parallel"
tool = "t"
"#;
    let j: Job = toml::from_str(minimal).unwrap();
    j.validate().unwrap();
    assert_eq!(j.tolerance, 0.01);
    assert!(j.outputs.is_empty());
    let setup = &j.setups[0];
    assert_eq!(setup.places[0].orientation, Orientation::default());
    assert_eq!(setup.places[0].position, [0.0; 3]);
    assert!(setup.models.is_empty(), "every part of its layout");
    assert_eq!(j.layouts[0].parts[0], LayoutPart::of("m"));
    assert_eq!(setup.origin, Origin::default());
    let op = setup.operations.first().unwrap();
    assert_eq!(op.passes.stepover, 1.0);
    assert!(op.linking.reorder);
    assert!(
        !op.linking.allow_reverse,
        "reversing flips climb for conventional and must be asked for"
    );
}

/// Everything a job can say survives being written and read back, and the
/// written file leaves out what is only default.
#[test]
fn a_job_round_trips() {
    let mut j = sample();
    j.layouts[0].stocks.push(StockDef {
        expressions: Default::default(),
        name: "plate".into(),
        material: None,
        spec: StockSpec::FixedBox(FixedBox::at([-5.0, -5.0, -12.5], [110.0, 60.0, 25.0])),
    });
    j.models.push(ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "stl".into(),
        path: "../meshes/other.stl".into(),
        units: Some(LengthUnit::Inch),
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    j.layouts[0].parts.push(LayoutPart {
        transform: Transform {
            position: [10.0, -20.0, 0.5],
            rotation: [90.0, 0.0, -45.0],
            scale: [1.0, 1.0, 2.0],
        },
        ..LayoutPart::of("stl")
    });
    let mut bottom = Setup::holding("bottom", "block");
    bottom.models = vec!["stl".into(), "part".into()];
    bottom.starts_from = Some("top".into());
    bottom.places[0].orientation = Orientation {
        z: Axis::NegZ,
        x: Axis::PosY,
    };
    bottom.origin = Origin::BoxPoint {
        of: BoxOf::Stock,
        x: Along::Min,
        y: Along::Center,
        z: Along::Max,
        offset: [0.0, 0.0, -1.5],
    };
    j.layouts[0].stocks.push(StockDef {
        expressions: Default::default(),
        name: "board".into(),
        material: None,
        spec: StockSpec::FixedBox(FixedBox {
            size: [300.0, 200.0, 19.0],
            models: vec!["part".into()],
            place: [
                Place::Center {},
                Place::Min { offset: 5.0 },
                Place::At { coordinate: -1.0 },
            ],
        }),
    });
    let mut unfinished = j.setups[0].operations[1].clone();
    unfinished.tool = None;
    bottom.operations = vec![unfinished];
    j.setups.push(bottom);
    j.setups[0].origin = Origin::ModelOrigin {
        offset: [1.0, 2.0, 3.0],
    };
    j.machines
        .insert("router".into(), Machine::posting("profiles/mine.toml"));
    j.outputs.push(NcProgram {
        folder: Some("nc/mine".into()),
        files: Files::PerSetup,
        auto: true,
        setups: vec![OutputSetup {
            name: "bottom".into(),
            wcs: 55,
            file: Some("bottom-side".into()),
            operations: Some(vec!["finish".into()]),
            posted: Some("9f2c".into()),
            posted_operations: vec![PostedOperation {
                name: "finish".into(),
                fingerprint: "41d0".into(),
            }],
            posted_files: Some(vec![PostedFile {
                name: "bottom-side.nc".into(),
                content: "c41b".into(),
            }]),
        }],
        ..NcProgram::new("mine", "router")
    });

    let text = toml::to_string(&j).unwrap();
    let again: Job = toml::from_str(&text).unwrap();
    assert_eq!(again, j, "{text}");

    // Written and no file made is kept apart from never written with files
    // recorded: an empty list is written, and read back as one.
    let mut none = j.clone();
    let mine = none.outputs.len() - 1;
    none.outputs[mine].setups[0].posted_files = Some(Vec::new());
    let text = toml::to_string(&none).unwrap();
    assert!(text.contains("posted_file = []"), "{text}");
    let again: Job = toml::from_str(&text).unwrap();
    assert_eq!(again, none, "{text}");
    none.outputs[mine].setups[0].posted_files = None;
    let text = toml::to_string(&none).unwrap();
    assert!(!text.contains("posted_file"), "{text}");
    assert!(text.contains("starts_from = \"top\""), "{text}");
    assert!(
        text.contains("[[output.setup.posted_operation]]\nname = \"finish\""),
        "{text}"
    );
    assert!(text.contains("post = \"profiles/mine.toml\""), "{text}");
    // Defaults are not written out.
    let plain = toml::to_string(&sample()).unwrap();
    assert!(!plain.contains("starts_from"), "{plain}");
    assert!(!plain.contains("orientation"), "{plain}");
    assert!(!plain.contains("position"), "{plain}");
    assert!(!plain.contains("below"), "{plain}");
    assert!(!plain.contains("transform"), "{plain}");
    assert!(!plain.contains("copies"), "{plain}");
    assert!(
        plain.contains("[[setup.place]]\nlayout = \"block\""),
        "{plain}"
    );
    assert!(
        !plain.contains("wcs") && !plain.contains("post ="),
        "{plain}"
    );
    assert!(plain.contains("[[output.setup]]"), "{plain}");
}

/// An NC program that says nothing but its name and its machine, and a setup
/// it writes that says nothing but its name: into the job's folder, one file
/// for each operation, not of its own accord; the setup at G54, its files
/// named after it, every operation of it, not posted yet. One that names no
/// machine is refused: its post is its machine's. A machine that says nothing
/// posts for Masso.
#[test]
fn an_nc_program_has_defaults() {
    let o: NcProgram =
        toml::from_str("name = \"n\"\nmachine = \"m\"\n[[setup]]\nname = \"top\"\n").unwrap();
    assert_eq!((o.machine.as_str(), &o.folder), ("m", &None));
    assert_eq!(o.files, Files::PerOperation);
    assert!(!o.auto);
    let s = &o.setups[0];
    assert_eq!(
        (s.wcs, s.file_name(), s.posted.as_deref()),
        (54, "top".to_string(), None)
    );
    assert!(s.takes("anything"));
    assert_eq!(
        toml::to_string(&o).unwrap(),
        "name = \"n\"\nmachine = \"m\"\n\n[[setup]]\nname = \"top\"\n"
    );
    let none = toml::from_str::<NcProgram>("name = \"n\"\n").unwrap_err();
    assert!(none.to_string().contains("machine"), "{none}");
    let m: Machine = toml::from_str("").unwrap();
    assert_eq!(m.post, "masso");
    assert!(m.says_only_its_post());
    assert_eq!(toml::to_string(&m).unwrap(), "");
}

/// The three ways an NC program's files are written, each by its name in a
/// job file.
#[test]
fn files_are_named_in_a_job_file() {
    for (files, name) in [
        (Files::PerOperation, "per-operation"),
        (Files::PerSetup, "per-setup"),
        (Files::PerTool, "per-tool"),
    ] {
        let text = format!("name = \"n\"\nmachine = \"m\"\nfiles = \"{name}\"\n");
        let o: NcProgram = toml::from_str(&text).unwrap();
        assert_eq!(o.files, files, "{name}");
        let written = toml::to_string(&o).unwrap();
        assert_eq!(
            written.contains(&format!("files = \"{name}\"")),
            files != Files::PerOperation,
            "{written}"
        );
    }
}

/// What an NC program writes is checked: its setups and their operations
/// are the job's, each once; its work offsets are G54 to G59; a file name of
/// its own is one as it is; two setups' files are not named alike in one
/// folder; and its machine is the job's.
#[test]
fn an_nc_program_writes_what_the_job_has() {
    fn refused(change: impl Fn(&mut Job), what: &str) {
        let mut bad = sample();
        change(&mut bad);
        let err = bad.validate().unwrap_err();
        assert!(err.to_string().contains(what), "{what}: {err}");
    }
    let j = sample();
    j.validate().unwrap();
    refused(
        |j| j.outputs[0].setups[0].name = "side".into(),
        "writes setup 'side'",
    );
    refused(
        |j| j.outputs[0].setups[0].operations = Some(vec!["polish".into()]),
        "operation 'polish'",
    );
    refused(
        |j| j.outputs[0].setups[0].operations = Some(vec!["rough".into(), "rough".into()]),
        "operation 'rough'",
    );
    refused(|j| j.outputs[0].setups[0].wcs = 53, "work offset 53");
    refused(
        |j| j.outputs[0].setups[0].file = Some("top side".into()),
        "'top side'",
    );
    refused(|j| j.outputs[0].setups[0].file = Some(String::new()), "''");
    refused(
        |j| {
            let again = j.outputs[0].setups[0].clone();
            j.outputs[0].setups.push(again);
        },
        "writes setup 'top' twice",
    );
    refused(
        |j| {
            let mut other = j.outputs[0].clone();
            other.name = "other".into();
            other.setups[0].file = Some("TOP".into());
            j.outputs.push(other);
        },
        "name their files 'top'",
    );
    refused(
        |j| {
            let other = j.outputs[0].clone();
            j.outputs.push(other);
        },
        "two NC programs called 'masso'",
    );
    refused(
        |j| j.outputs[0].machine = "router".into(),
        "NC program 'masso' is cut on machine 'router'",
    );
    // A name typed may have `_`, which a setup's name made into one never does.
    let mut typed = j.clone();
    typed.outputs[0].setups[0].file = Some("top_side-2".into());
    typed.validate().unwrap();
    assert_eq!(typed.outputs[0].setups[0].file_name(), "top_side-2");
    let mut named = j.clone();
    named.outputs[0].setups[0].file = None;
    named.setups[0].name = "top side_1".into();
    named.outputs[0].setups[0].name = "top side_1".into();
    assert_eq!(named.outputs[0].setups[0].file_name(), "top-side-1");
    // In another folder, the same name is another file.
    let mut ok = j.clone();
    let mut other = ok.outputs[0].clone();
    other.name = "other".into();
    other.folder = Some("other".into());
    ok.outputs.push(other);
    ok.validate().unwrap();
}

/// What names a setup or an operation is carried through the NC programs
/// when it is renamed, and taken out when it is removed; the machines a
/// setup is generated for are those of the NC programs that write it, each
/// once, or none.
#[test]
fn nc_programs_follow_their_setups() {
    let mut j = sample();
    j.outputs[0].setups[0].operations = Some(vec!["finish".into()]);
    j.setups[0].name = "upper".into();
    j.rename_setup_refs("top", "upper");
    j.rename_operation_refs("upper", "finish", "smooth");
    assert_eq!(j.outputs[0].setups[0].name, "upper");
    assert_eq!(
        j.outputs[0].setups[0].operations.as_deref(),
        Some(&["smooth".to_string()][..])
    );
    j.remove_operation_refs("upper", "smooth");
    assert_eq!(j.outputs[0].setups[0].operations.as_deref(), Some(&[][..]));
    assert_eq!(j.remove_setup("upper"), Some(Vec::new()));
    assert!(j.setups.is_empty());
    assert!(j.outputs[0].setups.is_empty());
    assert_eq!(j.remove_setup("upper"), None);

    let mut j = sample();
    assert_eq!(j.machines_of(0), [Some("masso")]);
    assert_eq!(j.first_machine(0), Some("masso"));
    for (name, machine) in [("a", "router"), ("b", "masso"), ("c", "router")] {
        let mut o = j.outputs[0].clone();
        o.name = name.into();
        o.folder = Some(name.into());
        o.machine = machine.into();
        j.outputs.push(o);
    }
    assert_eq!(j.machines_of(0), [Some("masso"), Some("router")]);
    j.outputs.remove(0);
    assert_eq!(j.machines_of(0), [Some("router"), Some("masso")]);
    assert_eq!(j.first_machine(0), Some("router"));
    j.outputs.clear();
    assert_eq!(j.machines_of(0), [None]);
    assert!(j.machines_of(1).is_empty());
}

/// A fixed box is written with a place on each axis, and read back the same.
#[test]
fn a_fixed_box_is_written_with_a_place_on_each_axis() {
    let mut j = sample();
    j.layouts[0].stocks.push(StockDef {
        expressions: Default::default(),
        name: "board".into(),
        material: None,
        spec: StockSpec::FixedBox(FixedBox::centred([10.0, 10.0, 10.0])),
    });
    let text = toml::to_string(&j.layouts[0].stocks[1]).unwrap();
    assert!(text.contains("from = \"center\""), "{text}");
    let again: StockDef = toml::from_str(&text).unwrap();
    assert_eq!(again, j.layouts[0].stocks[1]);
}

/// A setting the format does not have is refused, wherever it is written: an
/// operation's own settings and its strategy's are one table in the file, and a
/// stock's kind and its settings another, so those are checked too.
#[test]
fn unknown_settings_are_refused() {
    let refused = |from: &str, to: &str| {
        assert!(SAMPLE.contains(from), "{from}");
        let text = SAMPLE.replacen(from, to, 1);
        match toml::from_str::<Job>(&text) {
            Err(e) => assert!(e.to_string().contains("unknown field"), "{to}: {e}"),
            Ok(_) => panic!("read: {to}"),
        }
    };
    // An operation's stepdown belongs under its passes.
    refused("angle = 90.0\n", "angle = 90.0\nstepdown = 2.0\n");
    refused(
        "strategy = \"pocket-clearing\"\n",
        "strategy = \"pocket-clearing\"\nstepdwon = 2.0\n",
    );
    refused("plunge_feed = 400.0 }", "plunge_feed = 400.0, leeds = {} }");
    refused(
        "margin = [2.0, 2.0, 1.0]\n",
        "margin = [2.0, 2.0, 1.0]\nsize = 3.0\n",
    );
    refused("version = 5\n", "version = 5\nunits = \"mm\"\n");
    // A model is a shape: where it stands is a part's.
    refused(
        "path = \"part.step\"\n",
        "path = \"part.step\"\ntransform = { position = [1.0, 0.0, 0.0] }\n",
    );
    refused(
        "model = \"part\"\n",
        "model = \"part\"\nrotation = \"none\"\n",
    );
    refused(
        "layout = \"block\"\n",
        "layout = \"block\"\nstocks = [\"block\"]\n",
    );
    refused(
        "name = \"top\"\n",
        "name = \"top\"\norientation = { z = \"-z\" }\n",
    );
    refused("wcs = 54\n", "wcs = 54\npost = \"masso\"\n");
    // An NC program's post is its machine's.
    refused(
        "machine = \"masso\"\n",
        "machine = \"masso\"\npost = \"masso\"\n",
    );
    refused("number = 2\n", "number = 2\nflute = 2\n");
    refused(
        "wcs = 54\n",
        "wcs = 54\norigin = { kind = \"model-origin\", x = 1.0 }\n",
    );
    refused(
        "margin = [2.0, 2.0, 1.0]\n",
        "margin = [2.0, 2.0, 1.0]\n[[layout.stock]]\nname = \"b\"\nkind = \"fixed-box\"\nsize = [1.0, 1.0, 1.0]\n\
         x = { from = \"center\", offset = 3.0 }\ny = { from = \"center\" }\nz = { from = \"center\" }\n",
    );
    // What is written where it belongs still reads.
    let fine = SAMPLE.replacen("angle = 90.0\n", "angle = 90.0\nenabled = true\n", 1);
    toml::from_str::<Job>(&fine).unwrap();
}

/// A profile's leads are a quarter turn, and every size a tenth of the tool,
/// unless given; and nothing past the default is written.
#[test]
fn leads_are_a_tenth_of_the_tool_unless_given() {
    let l = Leads::default().sizes(6.35);
    assert_eq!((l.radius, l.straight, l.vertical), (0.635, 0.635, 0.635));
    assert_eq!(l.sweep, 90.0);
    assert_eq!(toml::to_string(&Leads::default()).unwrap(), "");
    let given = Leads {
        vertical: Some(0.0),
        ..Leads::default()
    };
    assert_eq!(given.sizes(6.35).vertical, 0.0, "zero for none");
    let text = SAMPLE.replacen(
        "strategy = \"parallel\"\n",
        "strategy = \"profile\"\nlinking = { entry = \"plunge\", leads = { straight = 1.0 } }\n",
        1,
    )
    .replace("angle = 90.0\n", "");
    let j: Job = toml::from_str(&text).unwrap();
    j.validate().unwrap();
    let linking = &j.setups[0].operations[1].linking;
    assert_eq!(linking.entry, Some(Entry::Plunge));
    assert_eq!(linking.leads.unwrap().straight, Some(1.0));
}

/// An entry the strategy does not offer is refused: adaptive clearing goes
/// down a helix or straight, and has no ring to ramp along.
#[test]
fn an_entry_not_offered_is_refused() {
    let adaptive = |entry: &str| {
        let text = SAMPLE
            .replacen(
                "strategy = \"parallel\"\n",
                &format!("strategy = \"adaptive\"\nlinking = {{ entry = \"{entry}\" }}\n"),
                1,
            )
            .replace("angle = 90.0\n", "")
            .replace(
                "passes = { stepover = 0.4, feed = 2400.0 }",
                "passes = { stepover = 0.4, feed = 2400.0, stepdown = 1.0 }",
            );
        toml::from_str::<Job>(&text).unwrap().validate()
    };
    adaptive("plunge").unwrap();
    assert!(matches!(
        adaptive("ramp"),
        Err(JobError::NotOffered {
            value: "ramp",
            strategy: "adaptive",
            ..
        })
    ));
}

/// A pocket's finishing passes are off unless asked for; asked for, each value
/// left out is its default for the tool, a value out of range is refused, and
/// only a pocket has them.
#[test]
fn a_pocket_finishes_its_walls_only_when_asked() {
    let pocket = |passes: &str| {
        let text = SAMPLE
            .replacen("strategy = \"parallel\"\n", "strategy = \"pocket\"\n", 1)
            .replace("angle = 90.0\n", "")
            .replace("passes = { stepover = 0.4, feed = 2400.0 }", passes);
        let j: Job = toml::from_str(&text).unwrap();
        (j.validate(), j.setups[0].operations[1].clone())
    };
    let (ok, op) = pocket("passes = { stepover = 0.4, feed = 2400.0 }");
    ok.unwrap();
    assert_eq!(op.finishing(6.0), None);
    let (ok, op) = pocket("passes = { stepover = 0.4, feed = 2400.0, finishing = {} }");
    ok.unwrap();
    let f = op.finishing(6.0).unwrap();
    assert_eq!((f.passes, f.feed, f.repeat), (1, 2400.0, false));
    assert!((f.stepover - 0.6).abs() < 1e-12);
    let (ok, op) = pocket(
        "passes = { stepover = 0.4, feed = 2400.0, finishing = { passes = 2, stepover = 0.25, feed = 900.0, repeat = true } }",
    );
    ok.unwrap();
    assert_eq!(
        op.finishing(6.0),
        Some(FinishingSizes {
            passes: 2,
            stepover: 0.25,
            feed: 900.0,
            repeat: true
        })
    );
    // Written as given, and read back the same.
    let text = toml::to_string(&op.passes).unwrap();
    assert_eq!(toml::from_str::<Passes>(&text).unwrap(), op.passes);
    for bad in ["passes = 0", "stepover = -1.0", "feed = 0.0"] {
        let (refused, _) = pocket(&format!(
            "passes = {{ stepover = 0.4, feed = 2400.0, finishing = {{ {bad} }} }}"
        ));
        assert!(
            matches!(refused, Err(JobError::BadValue { .. })),
            "{bad}: {refused:?}"
        );
    }
    // A profile beside its outline has them too; on the line, or facing, none.
    let mut profile = op.clone();
    profile.strategy = StrategySpec::named("profile").unwrap();
    assert_eq!(profile.finishing(6.0), op.finishing(6.0));
    if let StrategySpec::Profile { side, .. } = &mut profile.strategy {
        *side = ProfileSide::On;
    }
    assert_eq!(profile.finishing(6.0), None);
    profile.strategy = StrategySpec::named("face").unwrap();
    assert_eq!(profile.finishing(6.0), None);
}

/// A profile has leads unless they are turned off; off is written, and on at
/// the default sizes is not.
#[test]
fn leads_are_on_unless_turned_off() {
    let profile = |linking: &str| {
        let text = SAMPLE
            .replacen(
                "strategy = \"parallel\"\n",
                &format!("strategy = \"profile\"\n{linking}"),
                1,
            )
            .replace("angle = 90.0\n", "");
        let j: Job = toml::from_str(&text).unwrap();
        j.validate().unwrap();
        j.setups[0].operations[1].linking.clone()
    };
    assert_eq!(profile("").leads, Some(Leads::default()));
    assert_eq!(profile("linking = { leads = false }\n").leads, None);
    assert_eq!(
        profile("linking = { leads = true }\n").leads,
        Some(Leads::default())
    );
    let off = Linking {
        leads: None,
        ..Linking::default()
    };
    let text = toml::to_string(&off).unwrap();
    assert!(text.contains("leads = false"), "{text}");
    assert!(
        !toml::to_string(&Linking::default())
            .unwrap()
            .contains("leads")
    );
    let back: Linking = toml::from_str(&text).unwrap();
    assert_eq!(back, off);
    // A misspelt size is still refused.
    assert!(toml::from_str::<Linking>("leads = { radious = 1.0 }").is_err());
}

/// A fixed box needs a place on every axis.
#[test]
fn a_fixed_box_without_a_place_on_each_axis_is_refused() {
    let text =
        "kind = \"fixed-box\"\nname = \"p\"\nsize = [1.0, 1.0, 1.0]\nx = { from = \"center\" }\n";
    assert!(
        toml::from_str::<StockDef>(text).is_err(),
        "y and z are missing"
    );
}

/// A fixed box's place must be a number, and the models it is placed against
/// must be the job's.
#[test]
fn a_fixed_box_is_checked() {
    let mut j = sample();
    j.layouts[0].stocks.push(StockDef {
        expressions: Default::default(),
        name: "board".into(),
        material: None,
        spec: StockSpec::FixedBox(FixedBox {
            place: [
                Place::Min { offset: f64::NAN },
                Place::Center {},
                Place::Center {},
            ],
            ..FixedBox::centred([10.0, 10.0, 10.0])
        }),
    });
    assert!(matches!(j.validate(), Err(JobError::BadValue { .. })));
    j.layouts[0].stocks[1].spec = StockSpec::FixedBox(FixedBox {
        models: vec!["nothing".into()],
        ..FixedBox::centred([10.0, 10.0, 10.0])
    });
    assert!(matches!(j.validate(), Err(JobError::UnknownModel { .. })));
}

/// A stock's material reads as a person writes it, a species, a density, and
/// a grain along an axis or at an angle, and is written back the same; one
/// left out is not said, and is not written.
#[test]
fn a_stocks_material_reads_back_as_written() {
    let head = "name = \"b\"\nkind = \"around-models\"\n";
    let read = |m: &str| toml::from_str::<StockDef>(&format!("{head}material = {m}\n")).unwrap();
    let maple = read("{ kind = \"hardwood\", species = \"hard-maple\", grain = \"x\" }");
    assert_eq!(
        maple.material,
        Some(Material {
            species: Some(Species::HardMaple),
            grain: Some(Grain::Along(GrainAxis::X)),
            ..Material::of(MaterialKind::Hardwood)
        })
    );
    let board = read("{ kind = \"mdf\", density = 750, grain = 30 }");
    let m = board.material.unwrap();
    assert_eq!(
        (m.kind, m.density, m.grain),
        (MaterialKind::Mdf, Some(750.0), Some(Grain::Angle(30.0)))
    );
    for s in [maple, board] {
        let text = toml::to_string(&s).unwrap();
        assert_eq!(toml::from_str::<StockDef>(&text).unwrap(), s, "{text}");
    }
    let unsaid = toml::from_str::<StockDef>(head).unwrap();
    assert_eq!(unsaid.material, None);
    assert!(!toml::to_string(&unsaid).unwrap().contains("material"));
    assert!(
        toml::from_str::<StockDef>(&format!("{head}material = {{ kind = \"titanium\" }}\n"))
            .is_err()
    );
    // A steel's grade is written only where it is given.
    let steel = read("{ kind = \"steel\" }");
    assert_eq!(steel.material, Some(Material::of(MaterialKind::Steel)));
    let text = toml::to_string(&steel).unwrap();
    assert!(!text.contains("grade"), "{text}");
    let graded = read("{ kind = \"steel\", grade = \"alloy-pre-hardened\" }");
    assert_eq!(
        graded.material.unwrap().grade,
        Some(Grade::AlloyPreHardened)
    );
    let text = toml::to_string(&graded).unwrap();
    assert!(text.contains("grade = \"alloy-pre-hardened\""), "{text}");
    assert_eq!(toml::from_str::<StockDef>(&text).unwrap(), graded);
    for (kind, name) in [
        (MaterialKind::Steel, "steel"),
        (MaterialKind::Aluminium, "aluminium"),
        (MaterialKind::Brass, "brass"),
    ] {
        let m = read(&format!("{{ kind = \"{name}\" }}")).material.unwrap();
        assert_eq!(m.kind, kind);
    }
    for (grade, name) in [
        (Grade::Mild, "mild"),
        (Grade::AlloyAnnealed, "alloy-annealed"),
        (Grade::AlloyPreHardened, "alloy-pre-hardened"),
        (Grade::ToolAnnealed, "tool-annealed"),
    ] {
        let m = read(&format!("{{ kind = \"steel\", grade = \"{name}\" }}"))
            .material
            .unwrap();
        assert_eq!(m.grade, Some(grade));
    }
    assert!(
        toml::from_str::<StockDef>(&format!(
            "{head}material = {{ kind = \"steel\", grade = \"stainless\" }}\n"
        ))
        .is_err()
    );
    assert!(
        toml::from_str::<StockDef>(&format!(
            "{head}material = {{ kind = \"mdf\", colour = 1 }}\n"
        ))
        .is_err()
    );
}

/// A material says what can be: a species or a density, not both; a species
/// of its kind; a density a material has; and a setup's stocks are made of
/// one material.
#[test]
fn a_stocks_material_is_checked() {
    let mut j = sample();
    let mut with = |m: Material| {
        j.layouts[0].stocks[0].material = Some(m);
        j.validate()
    };
    let maple = Material {
        species: Some(Species::HardMaple),
        ..Material::of(MaterialKind::Hardwood)
    };
    assert!(with(maple).is_ok());
    assert!(matches!(
        with(Material {
            density: Some(700.0),
            ..maple
        }),
        Err(JobError::BadMaterial { .. })
    ));
    assert!(matches!(
        with(Material {
            kind: MaterialKind::Softwood,
            ..maple
        }),
        Err(JobError::BadMaterial { .. })
    ));
    for d in [0.0, 5000.0, f64::NAN] {
        let typed = Material {
            density: Some(d),
            ..Material::of(MaterialKind::Mdf)
        };
        assert!(matches!(with(typed), Err(JobError::BadValue { .. })), "{d}");
    }
    let askew = Material {
        grain: Some(Grain::Angle(f64::INFINITY)),
        ..maple
    };
    assert!(matches!(with(askew), Err(JobError::BadValue { .. })));
    j.layouts[0].stocks[0].material = Some(maple);
    j.layouts[0].stocks.push(StockDef {
        expressions: Default::default(),
        name: "board".into(),
        material: None,
        spec: StockSpec::FixedBox(FixedBox::centred([10.0, 10.0, 10.0])),
    });
    assert!(matches!(j.validate(), Err(JobError::MixedMaterials { .. })));
    j.layouts[0].stocks[1].material = Some(maple);
    assert!(j.validate().is_ok());
}

/// A metal takes no species, density or grain; a grade is a steel's only;
/// and a setup's stocks agree in grade too.
#[test]
fn a_metal_stock_is_checked() {
    let mut j = sample();
    let mut with = |m: Material| {
        j.layouts[0].stocks[0].material = Some(m);
        j.validate()
    };
    let steel = Material::of(MaterialKind::Steel);
    assert!(with(steel).is_ok());
    let graded = Material {
        grade: Some(Grade::ToolAnnealed),
        ..steel
    };
    assert!(with(graded).is_ok());
    for kind in [MaterialKind::Aluminium, MaterialKind::Brass] {
        assert!(with(Material::of(kind)).is_ok(), "{kind:?}");
    }
    let wrong = [
        Material {
            species: Some(Species::HardMaple),
            ..steel
        },
        Material {
            density: Some(7850.0),
            ..steel
        },
        Material {
            density: Some(700.0),
            ..Material::of(MaterialKind::Aluminium)
        },
        Material {
            grain: Some(Grain::Along(GrainAxis::X)),
            ..Material::of(MaterialKind::Brass)
        },
        Material {
            grade: Some(Grade::Mild),
            ..Material::of(MaterialKind::Aluminium)
        },
        Material {
            grade: Some(Grade::Mild),
            ..Material::of(MaterialKind::Hardwood)
        },
    ];
    for m in wrong {
        let found = with(m);
        assert!(
            matches!(found, Err(JobError::BadMaterial { .. })),
            "{m:?}: {found:?}"
        );
        // Each says what to do.
        let said = found.unwrap_err().to_string();
        assert!(said.contains("leave"), "{said}");
    }
    j.layouts[0].stocks[0].material = Some(steel);
    j.layouts[0].stocks.push(StockDef {
        expressions: Default::default(),
        name: "bar".into(),
        material: Some(graded),
        spec: StockSpec::FixedBox(FixedBox::centred([10.0, 10.0, 10.0])),
    });
    assert!(matches!(j.validate(), Err(JobError::MixedMaterials { .. })));
    j.layouts[0].stocks[1].material = Some(steel);
    assert!(j.validate().is_ok());
}

/// A boundary starts as the stock's, and is written only once chosen, and read
/// back the same.
#[test]
fn a_chosen_boundary_is_written() {
    let mut j = sample();
    assert_eq!(j.setups[0].operations[0].boundary.kind, Boundary::Stock);
    let text = toml::to_string(&j).unwrap();
    assert!(!text.contains("kind = \"stock\""), "{text}");
    j.setups[0].operations[0].boundary.kind = Boundary::Silhouette;
    let text = toml::to_string(&j).unwrap();
    assert!(text.contains("kind = \"silhouette\""), "{text}");
    let again: Job = toml::from_str(&text).unwrap();
    assert_eq!(again, j);
}

/// A file of another format is refused by name, not with a parse error about
/// some field.
#[test]
fn another_format_is_refused() {
    let mut j = sample();
    j.version = JOB_VERSION + 1;
    assert_eq!(
        j.validate(),
        Err(JobError::UnsupportedVersion(JOB_VERSION + 1))
    );
}

/// The reason heights are symbolic: the same job survives a different block.
#[test]
fn heights_resolve_against_the_setup() {
    let ctx = HeightContext {
        stock_top: 20.0,
        stock_bottom: -5.0,
        model_top: 18.0,
        model_bottom: 0.0,
        picked: None,
    };
    let cases = [
        (HeightRef::StockTop, 8.0, 28.0),
        (HeightRef::StockBottom, 0.0, -5.0),
        (HeightRef::ModelTop, 2.0, 20.0),
        (HeightRef::ModelBottom, -1.0, -1.0),
        (HeightRef::Absolute, 12.5, 12.5),
    ];
    for (reference, offset, want) in cases {
        let h = Height { reference, offset };
        assert_eq!(h.resolve(&ctx), want, "{reference:?} + {offset}");
    }
}

/// A top measured from the picks is their highest point, a bottom their
/// lowest, each plus the offset; with none found, the model's.
#[test]
fn a_height_from_the_selection_reads_the_picks() {
    let h = Height {
        reference: HeightRef::Selection,
        offset: -0.5,
    };
    let mut ctx = HeightContext {
        stock_top: 20.0,
        stock_bottom: -5.0,
        model_top: 18.0,
        model_bottom: 0.0,
        picked: Picks::of([6.0, 4.0, 9.0]),
    };
    assert_eq!(h.resolve_top(&ctx), 8.5);
    assert_eq!(h.resolve_bottom(&ctx), 3.5);
    ctx.picked = None;
    assert_eq!(h.resolve_top(&ctx), 17.5);
    assert_eq!(h.resolve_bottom(&ctx), -0.5);
    assert_eq!(Picks::of([]), None);
}

/// A 2D operation's levels over one piece of its outline: a height from the
/// selection reads the piece's picks, or all of them where it has none; an
/// empty bottom is the piece's lowest pick only when the picks are the outline.
#[test]
fn a_2d_area_is_measured_from_its_own_picks() {
    let ctx = HeightContext {
        stock_top: 20.0,
        stock_bottom: -5.0,
        model_top: 18.0,
        model_bottom: 0.0,
        picked: Picks::of([2.0, 12.0]),
    };
    let own = Picks::of([5.0, 7.0]);
    let from_picks = |offset| {
        Some(Height {
            reference: HeightRef::Selection,
            offset,
        })
    };
    let mut op = sample().setups[0].operations[0].clone();
    op.outline = Outline::Selection;
    op.heights.bottom = None;
    assert_eq!(HeightsUsed::of(&op).levels_2d(&ctx, own), (20.0, 5.0));
    assert_eq!(HeightsUsed::of(&op).levels_2d(&ctx, None), (20.0, 0.0));
    op.heights.bottom = from_picks(-0.5);
    op.heights.top = from_picks(1.0);
    assert_eq!(HeightsUsed::of(&op).levels_2d(&ctx, own), (8.0, 4.5));
    assert_eq!(HeightsUsed::of(&op).levels_2d(&ctx, None), (13.0, 1.5));
    op.heights.bottom = None;
    op.outline = Outline::Silhouette;
    assert_eq!(HeightsUsed::of(&op).levels_2d(&ctx, own).1, 0.0);
}

/// Only a top or a bottom is measured from the picks, only with something
/// picked, and never a drill's.
#[test]
fn heights_from_the_selection_need_picks() {
    let mut j = sample();
    let selection = Height {
        reference: HeightRef::Selection,
        offset: 0.0,
    };
    let op = &mut j.setups[0].operations[0];
    op.heights.bottom = Some(selection);
    assert!(matches!(j.validate(), Err(JobError::BadHeight { .. })));
    let op = &mut j.setups[0].operations[0];
    op.selection.edges.push(FeatureRef {
        model: "part".into(),
        index: 0,
        at: [0.0; 3],
    });
    j.validate().unwrap();
    let op = &mut j.setups[0].operations[0];
    op.heights.clearance = selection;
    assert!(matches!(j.validate(), Err(JobError::BadHeight { .. })));
    let op = &mut j.setups[0].operations[0];
    op.heights.clearance = Heights::default().clearance;
    op.strategy = crate::testing::drilling(None);
    assert!(op.cannot_measure_from_picks().is_some());

    let text = toml::to_string(&j).unwrap();
    assert!(text.contains(r#"ref = "selection""#), "{text}");
}

#[test]
fn a_taller_block_moves_the_clearance_with_it() {
    let h = Height {
        reference: HeightRef::StockTop,
        offset: 10.0,
    };
    let short = HeightContext {
        stock_top: 10.0,
        stock_bottom: 0.0,
        model_top: 8.0,
        model_bottom: 0.0,
        picked: None,
    };
    let tall = HeightContext {
        stock_top: 50.0,
        ..short
    };
    assert_eq!(h.resolve(&short), 20.0);
    assert_eq!(h.resolve(&tall), 60.0);
}

#[test]
fn tools_build_into_the_bullnose_family() {
    let j = sample();
    let flat = j.tools.get("rough-6-flat").unwrap().build().unwrap();
    assert_eq!(flat.max_radius(), 3.0);
    let flat = flat.bullnose().unwrap();
    assert_eq!(flat.corner(), 0.0, "a flat mill has no corner");

    let ball = j.tools.get("finish-4-ball").unwrap().build().unwrap();
    let ball = ball.bullnose().unwrap();
    assert_eq!(ball.corner(), 2.0, "a ball mill's corner fills its radius");
}

fn vbit() -> ToolSpec {
    toml::from_str("kind = \"cone\"\ndiameter = 6.35\nangle = 60.0\nnumber = 3\n").unwrap()
}

/// A V-bit reads with its angle, builds into a cone, and names what is wrong
/// with it where it is wrong.
#[test]
fn a_vbit_is_a_cone() {
    let v = vbit();
    assert!(v.check().is_empty(), "{:?}", v.check());
    let Cutter::Cone(cone) = v.build().unwrap() else {
        panic!("not a cone");
    };
    assert!((cone.rise() - 3f64.sqrt()).abs() < 1e-12);
    let text = toml::to_string(&v).unwrap();
    assert!(
        text.contains("angle = 60.0") && !text.contains("tip_diameter"),
        "{text}"
    );

    let field = |edit: fn(&mut ToolSpec)| {
        let mut t = vbit();
        edit(&mut t);
        t.check().into_iter().map(|e| e.field).collect::<Vec<_>>()
    };
    assert_eq!(field(|t| t.angle = None), ["angle"]);
    assert_eq!(field(|t| t.angle = Some(180.0)), ["angle"]);
    assert_eq!(field(|t| t.tip_diameter = 7.0), ["tip_diameter"]);
}

/// A drill drills and nothing else, and a drilling operation takes a drill or a
/// flat end mill.
#[test]
fn drills_drill_and_only_drill() {
    let drill: ToolSpec = toml::from_str("kind = \"drill\"\ndiameter = 6.0\nnumber = 4\n").unwrap();
    assert!(drill.check().is_empty(), "{:?}", drill.check());
    let Cutter::Cone(point) = drill.build().unwrap() else {
        panic!("a drill's point is a cone");
    };
    assert!((point.rise() - 1.0 / 59f64.to_radians().tan()).abs() < 1e-12);
    assert_eq!(point.tip(), 0.0);

    let mut j = sample();
    j.tools.insert("d".into(), drill);
    j.setups[0].operations[1].tool = Some("d".into());
    assert!(matches!(j.validate(), Err(JobError::WrongTool { .. })));
    j.setups[0].operations[1].strategy = crate::testing::drilling(Some(2.0));
    j.validate().unwrap();
    j.setups[0].operations[1].tool = Some("finish-4-ball".into());
    assert!(matches!(j.validate(), Err(JobError::WrongTool { .. })));
    j.setups[0].operations[1].tool = Some("d".into());
    j.setups[0].operations[1].strategy = crate::testing::drilling(Some(0.0));
    assert!(matches!(j.validate(), Err(JobError::BadValue { .. })));

    let text = toml::to_string(&j).unwrap();
    assert!(text.contains(r#"strategy = "drill""#), "{text}");
}

/// Every operation has stock to leave, and cuts with as much of it as its
/// strategy uses: a drill none, a profile on the line only its floor's. What
/// it does not use is not checked, so a drill with some left over still runs.
#[test]
fn stock_to_leave_is_what_the_strategy_uses() {
    let mut j = sample();
    j.tools.insert(
        "d".into(),
        toml::from_str("kind = \"drill\"\ndiameter = 6.0\nnumber = 4\n").unwrap(),
    );
    let op = &mut j.setups[0].operations[0];
    let leave = op.passes.stock_to_leave;
    assert_eq!(op.stock_to_leave(), leave);
    op.strategy = StrategySpec::Profile {
        side: ProfileSide::On,
        conventional: false,
    };
    assert_eq!(op.strategy.uses().stock_to_leave, Leave::Axial);
    assert_eq!(op.stock_to_leave().radial, 0.0);
    assert_eq!(op.stock_to_leave().axial, leave.axial);
    op.strategy = crate::testing::drilling(None);
    op.tool = Some("d".into());
    assert_eq!(op.stock_to_leave(), StockToLeave::default());
    assert_eq!(
        op.passes.stock_to_leave, leave,
        "kept, for a strategy that uses it"
    );
    j.validate().unwrap();
}

/// Each strategy said to be reviewed is one a job file can name, so one
/// misspelt there cannot quietly leave it marked untested; and one not
/// reviewed validates as before.
#[test]
fn the_reviewed_strategies_are_strategies() {
    for name in REVIEWED {
        let s = StrategySpec::named(name).unwrap();
        assert!(s.reviewed(), "{name}");
    }
    let j = sample();
    assert!(!j.setups[0].operations[0].strategy.reviewed());
    j.validate().unwrap();
}

/// Adaptive clearing has no deepest step cut of its own: its passes stay on
/// their levels. Its links and the check cut with the default, whatever is
/// set, and what is set is kept, unchecked, for a strategy that has one.
#[test]
fn adaptive_has_no_deepest_step_cut() {
    let mut j = sample();
    let op = &mut j.setups[0].operations[0];
    op.passes.max_cut_step = 3.0;
    assert!(op.strategy.uses().cut_step);
    assert_eq!(op.max_cut_step(), 3.0);
    op.strategy = StrategySpec::named("adaptive").unwrap();
    assert!(!op.strategy.uses().cut_step);
    assert_eq!(op.max_cut_step(), Passes::default().max_cut_step);
    op.passes.max_cut_step = -1.0;
    assert_eq!(op.max_cut_step(), Passes::default().max_cut_step);
    j.validate().unwrap();
}

/// Drilling has no largest drop while cutting either: each hole is fed
/// straight down. A drilling job that sets one still reads, keeps it as
/// written, and cuts with the default.
#[test]
fn drilling_has_no_largest_drop_while_cutting() {
    let mut j = sample();
    let op = &mut j.setups[0].operations[0];
    op.strategy = StrategySpec::named("drill").unwrap();
    op.passes.max_cut_step = 3.0;
    assert!(!op.strategy.uses().cut_step);
    assert_eq!(op.max_cut_step(), Passes::default().max_cut_step);
    let text = toml::to_string(&j).unwrap();
    assert!(text.contains("max_cut_step = 3.0"), "{text}");
    let again: Job = toml::from_str(&text).unwrap();
    assert_eq!(again.setups[0].operations[0].passes.max_cut_step, 3.0);
}

/// Negative stock to leave cuts past the part: by less than the tool's radius
/// beside, and in 3D by no more than a round end's corner radius down.
/// Anything but a number is refused.
#[test]
fn stock_to_leave_may_be_negative_within_the_tool() {
    let mut j = sample();
    // The finish is a 4 mm ball in 3D: radius and corner are both 2 mm.
    let leave = |j: &mut Job, radial: f64, axial: f64| {
        j.setups[0].operations[1].passes.stock_to_leave = StockToLeave { radial, axial };
        j.validate()
    };
    leave(&mut j, -0.1, -0.1).unwrap();
    leave(&mut j, -1.9, -2.0).unwrap();
    assert!(matches!(
        leave(&mut j, -2.0, 0.0),
        Err(JobError::WrongTool { .. })
    ));
    assert!(matches!(
        leave(&mut j, 0.0, -2.1),
        Err(JobError::WrongTool { .. })
    ));
    assert!(matches!(
        leave(&mut j, f64::NAN, 0.0),
        Err(JobError::BadValue { .. })
    ));
    leave(&mut j, 0.0, 0.0).unwrap();
    // A flat mill's end is flat, and a 2D floor any depth: down is not limited.
    let op = &mut j.setups[0].operations[0];
    op.passes.stock_to_leave = StockToLeave {
        radial: -0.5,
        axial: -5.0,
    };
    j.validate().unwrap();
    j.setups[0].operations[1].strategy = StrategySpec::Pocket {
        conventional: false,
    };
    leave(&mut j, 0.0, -5.0).unwrap();
}

/// A stepover wider than the tool leaves ridges between passes, and is refused;
/// a profile, which has none, is not held to its.
#[test]
fn a_stepover_wider_than_the_tool_is_refused() {
    let mut j = sample();
    // The finish is a 4 mm ball.
    j.setups[0].operations[1].passes.stepover = 4.0;
    j.validate().unwrap();
    j.setups[0].operations[1].passes.stepover = 4.5;
    assert!(matches!(j.validate(), Err(JobError::WrongTool { .. })));
    j.setups[0].operations[1].strategy = StrategySpec::Profile {
        side: ProfileSide::Outside,
        conventional: false,
    };
    j.validate().unwrap();
}

/// Roughing starts leaving half a millimetre for the finish; the rest cut to
/// size. None written is none left.
#[test]
fn roughing_leaves_stock_to_start_and_none_is_not_written() {
    let rough = StrategySpec::PocketClearing {
        min_ring_length: 3.0,
        conventional: false,
        flat_areas: true,
    };
    assert_eq!(
        rough.default_stock_to_leave(),
        StockToLeave {
            radial: 0.5,
            axial: 0.5
        }
    );
    assert_eq!(
        StrategySpec::Parallel { angle: 0.0 }.default_stock_to_leave(),
        StockToLeave::default()
    );
    let mut j = sample();
    j.setups[0].operations[0].passes.stock_to_leave = StockToLeave::default();
    let text = toml::to_string(&j).unwrap();
    assert!(!text.contains("stock_to_leave"), "{text}");
    let again: Job = toml::from_str(&text).unwrap();
    assert_eq!(again, j);
}

/// Every strategy says how it keeps clear of a setup's fixtures, as decision
/// 0080 has it: the clearings planned round them, each feature whole or not
/// at all, a 2D chamfer's round a hole whole and the rest of its edges
/// trimmed, and every other trimmed. The match names every strategy, so a new
/// one is not built until it is given an answer here.
#[test]
fn every_strategy_says_how_it_keeps_clear_of_fixtures() {
    use crate::job::KeepsClear;
    let stated = |s: &StrategySpec| match s {
        StrategySpec::Adaptive { .. }
        | StrategySpec::PocketClearing { .. }
        | StrategySpec::Contour { .. }
        | StrategySpec::Ramp { .. }
        | StrategySpec::Flat { .. }
        | StrategySpec::Pocket { .. }
        | StrategySpec::Adaptive2d { .. } => KeepsClear::Planned,
        StrategySpec::Drill { .. }
        | StrategySpec::Bore { .. }
        | StrategySpec::Circular { .. }
        | StrategySpec::Thread { .. }
        | StrategySpec::Slot { .. }
        | StrategySpec::Engrave { .. } => KeepsClear::Whole,
        StrategySpec::Chamfer2d { .. } => KeepsClear::WholeRoundHoles,
        StrategySpec::Profile { .. }
        | StrategySpec::Face { .. }
        | StrategySpec::Trace { .. }
        | StrategySpec::Parallel { .. }
        | StrategySpec::Scallop { .. }
        | StrategySpec::Spiral3d { .. }
        | StrategySpec::GrainFinish { .. }
        | StrategySpec::Pencil { .. }
        | StrategySpec::Project { .. }
        | StrategySpec::Morph { .. }
        | StrategySpec::Spiral { .. }
        | StrategySpec::Radial { .. }
        | StrategySpec::MorphedSpiral { .. } => KeepsClear::Trimmed,
    };
    let names = [
        "parallel",
        "scallop",
        "3d-spiral",
        crate::job::GRAIN_FINISH,
        "contour",
        "ramp",
        "pencil",
        "project",
        "morph",
        "flat",
        "spiral",
        "radial",
        "morphed-spiral",
        "pocket-clearing",
        "adaptive",
        "profile",
        "pocket",
        "face",
        "drill",
        "bore",
        "circular",
        "slot",
        "trace",
        "chamfer-2d",
        "engrave",
        "adaptive-2d",
        "thread",
    ];
    for name in names {
        let spec = StrategySpec::named(name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(spec.uses().fixtures, stated(&spec), "{name}");
    }
    // Each way: trimmed, whole, or both.
    assert!(KeepsClear::Trimmed.trims() && !KeepsClear::Trimmed.whole_features());
    assert!(!KeepsClear::Whole.trims() && KeepsClear::Whole.whole_features());
    assert!(!KeepsClear::Planned.trims() && !KeepsClear::Planned.whole_features());
    let chamfer = KeepsClear::WholeRoundHoles;
    assert!(chamfer.trims() && chamfer.whole_features());
}

/// What each strategy uses of the settings every operation has.
#[test]
fn each_strategy_says_what_it_uses() {
    let parallel = StrategySpec::Parallel { angle: 0.0 }.uses();
    // Into material over a pass start, finishing plunges: it has no ramp.
    assert!(parallel.lead_radius && !parallel.tabs && !parallel.ramp && !parallel.leads);
    let pocket = StrategySpec::Pocket {
        conventional: false,
    }
    .uses();
    assert!(pocket.stepover && !pocket.tabs && pocket.ramp && !pocket.leads);
    let profile = StrategySpec::Profile {
        side: ProfileSide::Outside,
        conventional: false,
    }
    .uses();
    assert!(!profile.stepover && profile.tabs && profile.leads);
    assert_eq!(profile.entries, [Entry::Helix, Entry::Plunge, Entry::Ramp]);
    // A pocket, 2D or 3D, goes down a helix by default.
    assert_eq!(pocket.entries, [Entry::Helix, Entry::Ramp, Entry::Plunge]);
    let clearing = StrategySpec::named("pocket-clearing").unwrap().uses();
    assert_eq!(clearing.entries, [Entry::Helix, Entry::Ramp, Entry::Plunge]);
    assert!(
        parallel.entries.is_empty(),
        "a finishing pass has no choice of entry"
    );
    // 3D adaptive clearing has no ring to ramp along.
    let adaptive = StrategySpec::named("adaptive").unwrap().uses();
    assert_eq!(adaptive.entries, [Entry::Helix, Entry::Plunge]);
    assert_eq!(profile.stock_to_leave, Leave::Both);
    let drill = crate::testing::drilling(None).uses();
    assert_eq!(drill.stock_to_leave, Leave::None);
    assert!(!drill.stepover && !drill.tabs && !drill.stay_down && !drill.ramp);
}

/// A V-bit finishes, but neither roughs in Z levels nor leaves stock.
#[test]
fn a_vbit_is_refused_where_it_cannot_cut() {
    let mut j = sample();
    j.tools.insert("v".into(), vbit());
    j.tools.get_mut("v").unwrap().number = 5;
    j.setups[0].operations[1].tool = Some("v".into());
    j.validate().unwrap();
    j.setups[0].operations[1].passes.stock_to_leave.radial = 0.2;
    assert!(matches!(j.validate(), Err(JobError::WrongTool { .. })));
    j.setups[0].operations[1].passes.stock_to_leave.radial = 0.0;
    j.setups[0].operations[0].tool = Some("v".into());
    j.setups[0].operations[0].passes.stock_to_leave = StockToLeave::default();
    assert!(matches!(j.validate(), Err(JobError::WrongTool { .. })));
}

#[test]
fn an_unknown_tool_is_caught_before_anything_runs() {
    let bad = SAMPLE.replace(r#"tool = "finish-4-ball""#, r#"tool = "nonesuch""#);
    let j: Job = toml::from_str(&bad).unwrap();
    assert_eq!(
        j.validate(),
        Err(JobError::UnknownTool {
            op: "top/finish".into(),
            tool: "nonesuch".into()
        })
    );
}

/// A new operation has no tool; it saves, but it does not run.
#[test]
fn an_operation_without_a_tool_does_not_run() {
    let mut j = sample();
    j.setups[0].operations[1].tool = None;
    assert!(j.check_common().is_ok());
    assert_eq!(
        j.validate(),
        Err(JobError::NoTool {
            op: "top/finish".into()
        })
    );
}

/// Catchable mistakes are caught up front, not part-way through an operation
/// with a half-built path in hand.
#[test]
fn unusable_values_are_rejected_up_front() {
    for (from, to) in [
        ("stepover = 0.4", "stepover = 0.0"),
        ("feed = 2400.0", "feed = -1.0"),
        ("tolerance = 0.02", "tolerance = 0.0"),
        ("wcs = 54", "wcs = 99"),
        ("stepdown = 2.0", "stepdown = 0.0"),
        ("margin = [2.0, 2.0, 1.0]", "margin = [2.0, -2.0, 1.0]"),
    ] {
        let j: Job = toml::from_str(&SAMPLE.replace(from, to)).unwrap();
        assert!(j.validate().is_err(), "{to} should be rejected");
    }
}

/// Layouts, setups and stocks name what they use, and a name that is not
/// there, or is there twice, stops the job.
#[test]
fn references_must_resolve() {
    let cases = [
        ("model = \"part\"\n", "model = \"nope\"\n"),
        ("layout = \"block\"\n", "layout = \"nope\"\n"),
        ("[[setup.place]]\nlayout = \"block\"\n", ""),
        (
            "name = \"top\"\n\n[[setup.place]]",
            "name = \"top\"\nmodels = [\"nope\"]\n\n[[setup.place]]",
        ),
        ("[[layout.part]]\nmodel = \"part\"\n", ""),
        (
            "[[layout.stock]]\nname = \"block\"\nkind = \"around-models\"\nmargin = [2.0, 2.0, 1.0]\n",
            "",
        ),
    ];
    for (from, to) in cases {
        assert!(SAMPLE.contains(from), "{from}");
        let j: Job = toml::from_str(&SAMPLE.replacen(from, to, 1)).unwrap();
        assert!(j.validate().is_err(), "{to} should be rejected");
    }
    let mut j = sample();
    j.layouts[0].stocks[0].spec = StockSpec::AroundModels {
        models: vec!["ghost".into()],
        margin: [0.0; 3],
        below: 0.0,
    };
    assert!(matches!(
        j.check_common(),
        Err(JobError::UnknownModel { .. })
    ));
    let mut j = sample();
    j.setups.push(j.setups[0].clone());
    assert!(matches!(
        j.check_common(),
        Err(JobError::DuplicateName { what: "setup", .. })
    ));
}

/// A setup still being written does not stop another from running.
#[test]
fn one_setup_is_checked_on_its_own() {
    let mut j = sample();
    j.setups.push(Setup::new("bottom"));
    j.check_common().unwrap();
    j.check_setup(0).unwrap();
    assert_eq!(j.check_setup(1), Err(JobError::NoLayout("bottom".into())));
    j.setups[1].places.push(LayoutPlace::of("block"));
    j.check_setup(1).unwrap_err();
    assert!(j.validate().is_err());
}

#[test]
fn a_setup_with_no_operations_is_refused() {
    let mut j = sample();
    j.setups[0].operations.clear();
    assert_eq!(j.validate(), Err(JobError::NoOperations("top".into())));
    j.setups.clear();
    assert_eq!(j.validate(), Err(JobError::NoSetups));
}

/// A part is placed anywhere, turned any way and scaled by anything more than
/// nothing; a flattened or mirrored one is refused, by name.
#[test]
fn a_part_transform_must_be_a_real_one() {
    let mut j = sample();
    j.layouts[0].parts[0].transform = Transform {
        position: [1.0e4, -3.0, 0.0],
        rotation: [0.0, 180.0, 30.0],
        scale: [0.5, 0.5, 0.5],
    };
    assert_eq!(j.validate(), Ok(()));
    for scale in [0.0, -1.0, f64::NAN] {
        j.layouts[0].parts[0].transform.scale = [1.0, scale, 1.0];
        assert!(
            matches!(&j.validate(), Err(JobError::BadValue { field, .. }) if field == "layout 'block' part 'part'.transform.scale"),
            "{scale}: {:?}",
            j.validate()
        );
    }
}

#[test]
fn a_bad_orientation_is_refused() {
    let mut j = sample();
    j.setups[0].places[0].orientation = Orientation {
        z: Axis::PosX,
        x: Axis::NegX,
    };
    assert!(matches!(j.validate(), Err(JobError::BadOrientation { .. })));
}

/// A setup holds one layout or more, each at a place of its own, a layout
/// more than once where it is wanted more than once; one that holds none, a
/// layout the job does not have, or one at a position out of range, is
/// refused, saying so. A model standing at two places is two copies, so a
/// work zero picked on it is no one place.
#[test]
fn a_setup_holds_its_layouts_at_places() {
    let mut j = sample();
    j.setups[0].places.clear();
    assert_eq!(j.validate(), Err(JobError::NoLayout("top".into())));
    let mut j = sample();
    j.setups[0].places[0].layout = "board".into();
    assert_eq!(
        j.validate(),
        Err(JobError::UnknownLayout {
            setup: "top".into(),
            layout: "board".into()
        })
    );
    // Twice, the second moved along: taken.
    let mut j = sample();
    let mut again = j.setups[0].places[0].clone();
    again.position = [100.0, 0.0, 0.0];
    j.setups[0].places.push(again);
    j.validate().unwrap();
    // A position no machine has room for: refused, naming the place.
    j.setups[0].places[1].position = [f64::NAN, 0.0, 0.0];
    let e = j.validate().unwrap_err();
    assert!(e.to_string().contains("place.2.position.0"), "{e}");
    // The work zero on a model that stands at both places.
    j.setups[0].places[1].position = [100.0, 0.0, 0.0];
    j.setups[0].origin = Origin::Point {
        point: PointRef {
            model: "part".into(),
            snap: Snap::Vertex,
            index: 0,
            at: [0.0; 3],
        },
        offset: [0.0; 3],
    };
    let e = j.validate().unwrap_err();
    assert_eq!(
        e,
        JobError::ZeroOnCopies {
            setup: "top".into(),
            model: "part".into(),
            copies: 2,
            how: "the setup's places stand 2 copies of".into()
        }
    );
    // At one place, it is one place.
    j.setups[0].places.pop();
    j.validate().unwrap();
    // Laid twice in its layout (decision 0114), it stands twice.
    let mut second = j.layouts[0].parts[0].clone();
    second.transform.position[0] += 100.0;
    j.layouts[0].parts.push(second);
    let layout = j.layouts[0].name.clone();
    assert_eq!(
        j.validate().unwrap_err(),
        JobError::ZeroOnCopies {
            setup: "top".into(),
            model: "part".into(),
            copies: 2,
            how: format!("layout '{layout}' holds 2 copies of")
        }
    );
    // Without the pick, two of one model is a job.
    j.setups[0].origin = Origin::default();
    j.validate().unwrap();
}

/// A part repeated in a row or a grid (decision 0114): left out it is one
/// copy and is written as nothing; given, it reads back as written, its
/// numbers may be formulas, and its copies count where a pick must be one
/// place; refused on a sheet, with no copy either way or more than a sheet
/// may lay in all, and with copies closer than touching.
#[test]
fn a_part_repeats_in_a_row_or_a_grid() {
    let mut j = sample();
    assert_eq!(j.layouts[0].parts[0].repeat, Repeat::default());
    assert!(!toml::to_string(&j).unwrap().contains("repeat"));
    j.layouts[0].parts[0].repeat = Repeat {
        across: 3,
        down: 2,
        gap: 4.5,
    };
    j.validate().unwrap();
    assert_eq!(j.layouts[0].copies("part"), (6, None));
    let written = toml::to_string(&j).unwrap();
    assert!(
        written.contains("[layout.part.repeat]\nacross = 3\ndown = 2\ngap = 4.5\n"),
        "{written}"
    );
    assert_eq!(toml::from_str::<Job>(&written).unwrap(), j);
    let part: LayoutPart = toml::from_str("model = \"part\"\nrepeat = { across = 4 }").unwrap();
    assert_eq!(
        part.repeat,
        Repeat {
            across: 4,
            ..Repeat::default()
        }
    );

    // Its numbers from formulas.
    j.layouts[0].parts[0]
        .expressions
        .insert("repeat.across".into(), "2 + 3".into());
    j.layouts[0].parts[0]
        .expressions
        .insert("repeat.gap".into(), "1.5 * 2".into());
    assert_eq!(j.work_out_expressions(), []);
    assert_eq!(
        j.layouts[0].parts[0].repeat,
        Repeat {
            across: 5,
            down: 2,
            gap: 3.0
        }
    );
    j.layouts[0].parts[0].expressions.clear();

    // A work zero picked on it is no one place.
    j.setups[0].origin = Origin::Point {
        point: PointRef {
            model: "part".into(),
            snap: Snap::Vertex,
            index: 0,
            at: [0.0; 3],
        },
        offset: [0.0; 3],
    };
    let layout = j.layouts[0].name.clone();
    assert_eq!(
        j.validate().unwrap_err(),
        JobError::ZeroOnCopies {
            setup: "top".into(),
            model: "part".into(),
            copies: 10,
            how: format!("layout '{layout}' holds 10 copies of")
        }
    );
    j.setups[0].origin = Origin::default();

    let refused = |r: Repeat| {
        let mut j = j.clone();
        j.layouts[0].parts[0].repeat = r;
        j.validate().unwrap_err().to_string()
    };
    for (across, down) in [(0, 1), (1, 0), (1001, 1), (40, 26)] {
        let e = refused(Repeat {
            across,
            down,
            ..Repeat::default()
        });
        assert!(e.contains("at most 1000 copies"), "{e}");
    }
    let mut most = j.clone();
    most.layouts[0].parts[0].repeat = Repeat {
        across: 40,
        down: 25,
        gap: 0.0,
    };
    most.validate().unwrap();
    let e = refused(Repeat {
        gap: -0.5,
        ..Repeat::default()
    });
    assert!(e.contains("repeat.gap"), "{e}");
}

/// A setup that holds two layouts machines the parts of either, and its
/// stocks, at every place, are of one material.
#[test]
fn a_setup_of_two_layouts_is_of_one_material() {
    let mut j = sample();
    let mut other = j.layouts[0].clone();
    other.name = "second".into();
    j.layouts.push(other);
    let mut place = LayoutPlace::of("second");
    place.position = [0.0, 80.0, 0.0];
    j.setups[0].places.push(place);
    j.validate().unwrap();
    // A narrowing to a model neither holds names both.
    j.setups[0].models = vec!["stray".into()];
    j.models.push(ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "stray".into(),
        path: "stray.step".into(),
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    let e = j.validate().unwrap_err();
    assert_eq!(
        e,
        JobError::NotAPart {
            owner: "setup 'top'".into(),
            model: "stray".into(),
            layout: "block' or 'second".into()
        }
    );
    j.setups[0].models.clear();
    j.models.pop();
    j.layouts[1].stocks[0].material = Some(Material::of(MaterialKind::Mdf));
    let e = j.validate().unwrap_err();
    assert!(matches!(e, JobError::MixedMaterials { .. }), "{e}");
}

/// A layout's name is its own in the job, a stock's in its layout; a setup
/// machines parts of its layout only, and a stock is around them only.
#[test]
fn names_in_a_layout_are_its_own() {
    let mut j = sample();
    j.layouts.push(Layout::new("block"));
    assert!(matches!(j.validate(), Err(JobError::DuplicateName { .. })));
    let mut j = sample();
    let again = j.layouts[0].stocks[0].clone();
    j.layouts[0].stocks.push(again);
    assert_eq!(
        j.validate(),
        Err(JobError::DuplicateStock {
            layout: "block".into(),
            name: "block".into()
        })
    );
    // The same stock's name in another layout is that layout's own.
    let mut j = sample();
    let mut other = j.layouts[0].clone();
    other.name = "other".into();
    j.layouts.push(other);
    j.validate().unwrap();

    j.models.push(ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "spare".into(),
        path: "spare.step".into(),
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    j.setups[0].models = vec!["spare".into()];
    assert_eq!(
        j.validate(),
        Err(JobError::NotAPart {
            owner: "setup 'top'".into(),
            model: "spare".into(),
            layout: "block".into()
        })
    );
    j.setups[0].models.clear();
    j.layouts[0].stocks[0].spec = StockSpec::AroundModels {
        models: vec!["spare".into()],
        margin: [0.0; 3],
        below: 0.0,
    };
    assert_eq!(
        j.validate(),
        Err(JobError::NotAPart {
            owner: "stock 'block'".into(),
            model: "spare".into(),
            layout: "block".into()
        })
    );
}

/// A setup needs every part of its layout, those its stocks are around among
/// them, whether it machines them or not.
#[test]
fn a_setup_needs_the_models_its_stock_is_around() {
    let mut j = sample();
    j.models.push(ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "fixture".into(),
        path: "fixture.step".into(),
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    j.layouts[0].parts.push(LayoutPart::of("fixture"));
    j.setups[0].models = vec!["part".into()];
    j.layouts[0].stocks[0].spec = StockSpec::AroundModels {
        models: vec!["fixture".into()],
        margin: [0.0; 3],
        below: 0.0,
    };
    let names: Vec<&str> = j.models_for(0).iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["part", "fixture"]);
}

#[test]
fn strategy_parameters_belong_to_their_strategy() {
    let j = sample();
    let ops = &j.setups[0].operations;
    match ops[0].strategy {
        StrategySpec::PocketClearing { .. } => assert_eq!(ops[0].stepdown(), Some(2.0)),
        _ => panic!("first operation should be roughing"),
    }
    match ops[1].strategy {
        StrategySpec::Parallel { angle } => assert_eq!(angle, 90.0),
        _ => panic!("second operation should be finishing"),
    }
}

/// Every shipped example parses and validates.
#[test]
fn the_examples_validate() {
    let job: Job = toml::from_str(include_str!("../../../../examples/rail-jig.camcraft")).unwrap();
    job.validate().unwrap();
    let job: Job = toml::from_str(include_str!("../../../../examples/sheet.camcraft")).unwrap();
    job.validate().unwrap();
    sample().validate().unwrap();
}

const FULL_TOOL: &str = r#"
kind = "bullnose"
diameter = 6.0
corner = 0.5
number = 3
rpm = 16000
comment = "6mm bullnose"
flutes = 2
flute_length = 15.0
shoulder_length = 20.0
shank_diameter = 6.0
overall_length = 50.0
stickout = 25.0
material = "carbide"
vendor = "Amana"
product = "46170-K"
holder = { name = "ER20", segments = [{ diameter = 32.0, length = 20.0 }, { lower_diameter = 40.0, upper_diameter = 30.0, length = 30.0 }] }
spindle = "counter-clockwise"
coolant = "flood"

[[presets]]
name = "Roughing"
rpm = 16000
feed = 2000.0
plunge_feed = 400.0
ramp_feed = 700.0
stepdown = 3.0
stepover = 2.5
stock_to_leave = { radial = 0.3, axial = 0.2 }

[[presets]]
name = "Finishing"
comment = "light and slow"
stepover = 0.5
stock_to_leave = { radial = 0.0, axial = 0.0 }
"#;

/// Two tools are one as what is cut reads them ([`ToolSpec::cuts_as`]) exactly
/// where their copies without what decides no cut ([`ToolSpec::as_cut`]) are
/// equal, whichever field differs: what a run keeps of a tool and what it is
/// later held against must not come apart.
#[test]
fn tools_cut_alike_where_their_cut_copies_are_equal() {
    let tool: ToolSpec = toml::from_str(FULL_TOOL).unwrap();
    type Edit = fn(&mut ToolSpec);
    let decide_nothing: [Edit; 6] = [
        |t| t.id = Some("system:one".into()),
        |t| t.coating = Some(Coating::Tin),
        |t| t.presets[0].material = Some(MaterialKind::Steel),
        |t| t.presets[0].grade = Some(Grade::Mild),
        |t| t.presets[1].worked_out = true,
        |t| t.presets[1].ramp_angle = Some(2.0),
    ];
    let decide: [Edit; 31] = [
        |t| t.kind = ToolKind::Flat,
        |t| t.diameter += 1.0,
        |t| t.corner += 0.1,
        |t| t.angle = Some(90.0),
        |t| t.tip_diameter += 0.1,
        |t| t.pitch = Some(1.0),
        |t| t.number += 1,
        |t| t.rpm += 1,
        |t| t.comment.push('x'),
        |t| t.flutes = Some(3),
        |t| t.flute_length = None,
        |t| t.shoulder_length = None,
        |t| t.shank_diameter = None,
        |t| t.overall_length = None,
        |t| t.stickout = None,
        |t| t.material = Some(ToolMaterial::Hss),
        |t| t.centre_cutting = Some(false),
        |t| t.vendor = None,
        |t| t.product = None,
        |t| t.holder = None,
        |t| t.spindle = SpindleDirection::Clockwise,
        |t| t.coolant = Coolant::Off,
        |t| drop(t.presets.pop()),
        |t| t.presets[0].name.push('x'),
        |t| t.presets[1].comment.push('x'),
        |t| t.presets[0].rpm = None,
        |t| t.presets[0].feed = None,
        |t| t.presets[0].plunge_feed = None,
        |t| t.presets[0].ramp_feed = None,
        |t| t.presets[0].stepdown = None,
        |t| t.presets[1].stepover = None,
    ];
    assert!(tool.cuts_as(&tool));
    for (i, edit) in decide_nothing.iter().enumerate() {
        let mut other = tool.clone();
        edit(&mut other);
        assert_ne!(other, tool, "edit {i} changes nothing");
        assert!(tool.cuts_as(&other) && other.cuts_as(&tool), "edit {i}");
        assert_eq!(tool.as_cut(), other.as_cut(), "edit {i}");
        // What a run keeps is held against the job's own tool as it is.
        assert!(tool.as_cut().cuts_as(&other), "edit {i}");
    }
    for (i, edit) in decide.iter().enumerate() {
        let mut other = tool.clone();
        edit(&mut other);
        assert!(!tool.cuts_as(&other) && !other.cuts_as(&tool), "edit {i}");
        assert_ne!(tool.as_cut(), other.as_cut(), "edit {i}");
    }
    let mut other = tool.clone();
    other.presets[0].stock_to_leave = None;
    assert!(!tool.cuts_as(&other));
}

/// A machine that says everything a machine can.
const FULL_MACHINE: &str = r#"
id = "user:mill"
description = "A small gantry mill"
post = "grbl"
spindle = "ER20"
holders = true
nose = [{ diameter = 32.0, length = 20.0 }, { lower_diameter = 40.0, upper_diameter = 30.0, length = 30.0 }]
fastest_feed = 3000.0
min_rpm = 1000
max_rpm = 8000
power = 2.5
rated_rpm = 5030
reverses = false
coolant = ["flood"]
rough_conventional = true

[motion]
top_speed = [5000.0, 5000.0, 2000.0]
acceleration = [700.0, 700.0, 300.0]
junction_deviation = 0.006
"#;

/// Two machines are one as a run reads them ([`Machine::cuts_as`]) exactly
/// where their copies without what shapes no run ([`Machine::as_cut`]) are
/// equal, whichever field differs, as a tool's are.
#[test]
fn machines_cut_alike_where_their_cut_copies_are_equal() {
    let machine: Machine = toml::from_str(FULL_MACHINE).unwrap();
    assert_eq!(machine.fault(), None);
    type Edit = fn(&mut Machine);
    let decide_nothing: [Edit; 4] = [
        |m| m.id = None,
        |m| m.id = Some("system:other".into()),
        |m| m.post = DEFAULT_POST.into(),
        |m| {
            m.tool_numbers.insert("flat-6".into(), 12);
        },
    ];
    let decide: [Edit; 18] = [
        |m| m.description.push('x'),
        |m| m.spindle.push('x'),
        |m| m.holders = false,
        |m| {
            m.nose.pop();
        },
        |m| m.nose[0].length += 1.0,
        |m| m.motion = None,
        |m| m.motion.as_mut().unwrap().top_speed[2] += 1.0,
        |m| m.motion.as_mut().unwrap().acceleration[0] += 1.0,
        |m| m.motion.as_mut().unwrap().junction_deviation += 0.001,
        |m| m.fastest_feed = None,
        |m| m.min_rpm = None,
        |m| m.max_rpm = Some(9000),
        |m| m.power = None,
        |m| m.rated_rpm = None,
        |m| m.reverses = Some(true),
        |m| m.coolant = Some(Vec::new()),
        |m| m.coolant = None,
        |m| m.rough_conventional = false,
    ];
    assert!(machine.cuts_as(&machine));
    for (i, edit) in decide_nothing.iter().enumerate() {
        let mut other = machine.clone();
        edit(&mut other);
        assert_ne!(other, machine, "edit {i} changes nothing");
        assert!(
            machine.cuts_as(&other) && other.cuts_as(&machine),
            "edit {i}"
        );
        assert_eq!(machine.as_cut(), other.as_cut(), "edit {i}");
        // What a run keeps is held against the job's own machine as it is.
        assert!(machine.as_cut().cuts_as(&other), "edit {i}");
    }
    for (i, edit) in decide.iter().enumerate() {
        let mut other = machine.clone();
        edit(&mut other);
        assert_ne!(other, machine, "edit {i} changes nothing");
        assert!(
            !machine.cuts_as(&other) && !other.cuts_as(&machine),
            "edit {i}"
        );
        assert_ne!(machine.as_cut(), other.as_cut(), "edit {i}");
    }
}

/// A fully described tool reads, checks clean and writes back unchanged, which
/// is what copying between a library and a job relies on.
#[test]
fn a_fully_described_tool_round_trips() {
    let tool: ToolSpec = toml::from_str(FULL_TOOL).unwrap();
    assert!(tool.check().is_empty(), "{:?}", tool.check());
    assert_eq!(tool.material, Some(ToolMaterial::Carbide));
    assert_eq!(tool.holder.as_ref().unwrap().segments.len(), 2);
    let again: ToolSpec = toml::from_str(&toml::to_string(&tool).unwrap()).unwrap();
    assert_eq!(again, tool);
    // Absent stays absent: a minimal tool writes only what it has.
    let minimal = toml::to_string(&ToolSpec::default()).unwrap();
    assert!(
        !minimal.contains("flutes")
            && !minimal.contains("corner")
            && !minimal.contains("spindle")
            && !minimal.contains("coolant"),
        "{minimal}"
    );
    assert_eq!(tool.spindle, SpindleDirection::CounterClockwise);
    assert_eq!(tool.coolant, Coolant::Flood);
}

fn with(edit: impl FnOnce(&mut ToolSpec)) -> Vec<&'static str> {
    let mut tool: ToolSpec = toml::from_str(FULL_TOOL).unwrap();
    edit(&mut tool);
    tool.check().into_iter().map(|e| e.field).collect()
}

/// Each rule names the field it is about, so an editor can show it there.
#[test]
fn tool_checks_name_the_field_at_fault() {
    assert_eq!(with(|t| t.flutes = Some(0)), ["flutes"]);
    assert_eq!(with(|t| t.flute_length = Some(30.0)), ["flute_length"]);
    assert_eq!(with(|t| t.stickout = Some(60.0)), ["stickout"]);
    assert_eq!(with(|t| t.shank_diameter = Some(-1.0)), ["shank_diameter"]);
    assert_eq!(with(|t| t.corner = 4.0), ["corner"]);
    assert_eq!(with(|t| t.diameter = 0.0), ["diameter"]);
    assert_eq!(with(|t| t.rpm = 0), ["rpm"]);
    assert_eq!(with(|t| t.number = 0), ["number"]);
    assert_eq!(with(|t| t.presets[0].feed = Some(0.0)), ["presets.feed"]);
    // Beside, no less than takes the tool's whole radius, as an
    // operation's check has it.
    assert_eq!(
        with(|t| t.presets[0].stock_to_leave.as_mut().unwrap().radial = -3.0),
        ["presets.stock_to_leave"]
    );
    assert!(with(|t| t.presets[0].stock_to_leave.as_mut().unwrap().radial = -2.9).is_empty());
    assert_eq!(with(|t| t.presets[1].rpm = Some(0)), ["presets.rpm"]);
    assert_eq!(with(|t| t.presets[1].name = " ".into()), ["presets.name"]);
    assert_eq!(
        with(|t| t.presets[1].name = "Roughing".into()),
        ["presets.name"]
    );
    assert_eq!(
        with(|t| t.presets[0].stock_to_leave.as_mut().unwrap().axial = f64::NAN),
        ["presets.stock_to_leave"]
    );
    assert_eq!(
        with(|t| t.holder.as_mut().unwrap().segments[0].length = 0.0),
        ["holder"]
    );
    // Missing lengths are not wrong, only unknown.
    assert!(with(|t| t.shoulder_length = None).is_empty());
}

/// A bad field stops the job, as a bad diameter always has.
#[test]
fn a_bad_tool_field_stops_the_job() {
    let bad = SAMPLE.replace(
        "[tools.rough-6-flat]\n",
        "[tools.rough-6-flat]\nflutes = 0\n",
    );
    assert_ne!(bad, SAMPLE, "the edit must land");
    let job: Job = toml::from_str(&bad).unwrap();
    assert!(matches!(
        job.validate(),
        Err(JobError::BadToolField { ref source, .. }) if source.field == "flutes"
    ));
}

/// Two tools the job uses may not share a number, in any setup; a spare in the
/// table may, and one tool used by two operations is one tool.
#[test]
fn two_used_tools_may_not_share_a_number() {
    let clash = SAMPLE.replace("number = 2", "number = 1");
    assert_ne!(clash, SAMPLE, "the edit must land");
    let job: Job = toml::from_str(&clash).unwrap();
    assert!(matches!(
        job.validate(),
        Err(JobError::DuplicateToolNumber { number: 1, .. })
    ));

    let spare = format!("{SAMPLE}\n[tools.spare]\nkind = \"flat\"\ndiameter = 3.0\nnumber = 1\n");
    let job: Job = toml::from_str(&spare).unwrap();
    job.validate().unwrap();

    let mut shared = sample();
    let tool = shared.setups[0].operations[0].tool.clone();
    shared.setups[0].operations[1].tool = tool;
    shared.validate().unwrap();

    // Across setups: the machine has one tool table.
    let mut two = sample();
    let mut other = two.setups[0].clone();
    other.name = "bottom".into();
    two.setups.push(other);
    two.tools.get_mut("finish-4-ball").unwrap().number = 1;
    two.setups[0].operations.truncate(1);
    two.setups[1].operations.remove(0);
    assert!(matches!(
        two.validate(),
        Err(JobError::DuplicateToolNumber { number: 1, .. })
    ));
}

/// The sample with a second machine, `router`, and an NC program for it
/// writing the same setup.
fn two_machines() -> Job {
    let mut j = sample();
    j.machines.insert("router".into(), Machine::default());
    let mut other = j.outputs[0].clone();
    other.name = "router".into();
    other.folder = Some("router".into());
    other.machine = "router".into();
    j.outputs.push(other);
    j
}

/// The router's tool numbers, of [`two_machines`].
fn numbers_on_router(j: &mut Job) -> &mut BTreeMap<String, u32> {
    &mut j.machines.get_mut("router").unwrap().tool_numbers
}

/// A tool's number on a machine is the one the machine's table gives it, and
/// its own where the table does not list it, or the machine is not the job's.
#[test]
fn a_tool_not_listed_keeps_its_own_number() {
    let mut j = two_machines();
    j.machines
        .get_mut("router")
        .unwrap()
        .tool_numbers
        .insert("finish-4-ball".into(), 7);
    assert_eq!(j.tool_number_on("router", "finish-4-ball"), Some(7));
    assert_eq!(j.tool_number_on("router", "rough-6-flat"), Some(1));
    assert_eq!(j.tool_number_on("masso", "finish-4-ball"), Some(2));
    assert_eq!(j.tool_number_on("no such", "finish-4-ball"), Some(2));
    assert_eq!(j.tool_number_on("router", "no such"), None);
    assert_eq!(
        j.tools_written_by(&j.outputs[1]),
        ["rough-6-flat", "finish-4-ball"]
    );
    j.validate().unwrap();
}

/// On one machine, two tools its NC programs write may not come to one
/// number as it numbers them; another machine's NC programs, and a tool that
/// machine's NC programs do not write, are not counted.
#[test]
fn two_tools_on_one_machine_may_not_share_its_number() {
    let mut j = two_machines();
    numbers_on_router(&mut j).insert("finish-4-ball".into(), 1);
    match j.validate() {
        Err(JobError::DuplicateToolNumberOn {
            machine,
            number: 1,
            first,
            second,
        }) => {
            assert_eq!(
                (machine.as_str(), first.as_str(), second.as_str()),
                ("router", "rough-6-flat", "finish-4-ball")
            );
        }
        other => panic!("{other:?}"),
    }
    // The router writes only the rough: nothing clashes on it.
    j.outputs[1].setups[0].operations = Some(vec!["rough".into()]);
    j.validate().unwrap();
    // A spare's number clashes with nothing.
    j.outputs[1].setups[0].operations = None;
    numbers_on_router(&mut j).insert("finish-4-ball".into(), 3);
    j.tools.insert(
        "spare".into(),
        ToolSpec {
            number: 3,
            ..j.tools["rough-6-flat"].clone()
        },
    );
    j.validate().unwrap();
}

/// A machine's table naming a tool the job does not have is refused, naming
/// it, and so is a number nought there, as a tool's own is.
#[test]
fn a_machines_numbers_name_the_jobs_tools_from_one() {
    let mut j = two_machines();
    numbers_on_router(&mut j).insert("gone".into(), 5);
    match j.validate() {
        Err(e @ JobError::UnknownNumberedTool { .. }) => {
            assert_eq!(
                e.to_string(),
                "machine 'router' gives tool 'gone' a number, and the job has no such tool"
            );
        }
        other => panic!("{other:?}"),
    }
    // On a machine no NC program posts for too.
    j.outputs.pop();
    assert!(matches!(
        j.validate(),
        Err(JobError::UnknownNumberedTool { .. })
    ));
    numbers_on_router(&mut j).clear();
    numbers_on_router(&mut j).insert("rough-6-flat".into(), 0);
    assert!(matches!(
        j.validate(),
        Err(JobError::ZeroToolNumberOn { ref machine, ref tool })
            if machine == "router" && tool == "rough-6-flat"
    ));
}

/// Two used tools of one number of the job's own pass only where every
/// machine an NC program posts for numbers them apart; a job with no NC
/// program, or a machine that leaves them alike, refuses them as before.
#[test]
fn the_jobs_own_numbers_clash_unless_every_machine_parts_them() {
    let mut j = two_machines();
    j.tools.get_mut("finish-4-ball").unwrap().number = 1;
    let clash = |j: &Job| matches!(j.validate(), Err(JobError::DuplicateToolNumber { .. }));
    assert!(clash(&j), "no machine parts them");
    j.machines
        .get_mut("router")
        .unwrap()
        .tool_numbers
        .insert("finish-4-ball".into(), 4);
    assert!(clash(&j), "the masso does not");
    j.machines
        .get_mut("masso")
        .unwrap()
        .tool_numbers
        .insert("rough-6-flat".into(), 9);
    j.validate().unwrap();
    assert!(j.numbers_apart("rough-6-flat", "finish-4-ball"));
    let mut none = j.clone();
    none.outputs.clear();
    assert!(clash(&none), "with no NC program, nothing parts them");
}

/// A machine's table is written only where it lists a tool, and a job reads
/// back as it was written, with and without one.
#[test]
fn a_machines_numbers_round_trip() {
    let plain = two_machines();
    let text = toml::to_string(&plain).unwrap();
    assert!(!text.contains("tool_numbers"), "{text}");
    assert_eq!(toml::from_str::<Job>(&text).unwrap(), plain);
    let mut numbered = plain;
    numbered
        .machines
        .get_mut("router")
        .unwrap()
        .tool_numbers
        .insert("finish-4-ball".into(), 7);
    let text = toml::to_string(&numbered).unwrap();
    assert!(
        text.contains("[machines.router.tool_numbers]\nfinish-4-ball = 7\n"),
        "{text}"
    );
    assert_eq!(toml::from_str::<Job>(&text).unwrap(), numbered);
}

fn picked() -> Job {
    let mut j = sample();
    let s = &mut j.setups[0];
    s.origin = Origin::Point {
        point: PointRef {
            model: "part".into(),
            snap: Snap::CircleCenter,
            index: 41,
            at: [12.7, 6.35, 25.4],
        },
        offset: [0.0, 0.0, 1.0],
    };
    let op = &mut s.operations[1];
    op.selection.faces.push(FeatureRef {
        model: "part".into(),
        index: 12,
        at: [30.2, 14.0, 12.7],
    });
    op.selection.edges.push(FeatureRef {
        model: "part".into(),
        index: 3,
        at: [1.0, 2.0, 3.0],
    });
    op.boundary.containment = Containment::Inside;
    j
}

/// Picks survive being written and read back, and are written as the plan's
/// TOML shows them.
#[test]
fn picks_round_trip() {
    let j = picked();
    j.validate().unwrap();
    let text = toml::to_string(&j).unwrap();
    let again: Job = toml::from_str(&text).unwrap();
    assert_eq!(again, j, "{text}");
    assert!(text.contains(r#"kind = "point""#), "{text}");
    assert!(text.contains(r#"snap = "circle-center""#), "{text}");
    assert!(text.contains(r#"containment = "inside""#), "{text}");
    assert!(
        text.contains("[[setup.operation.selection.faces]]"),
        "{text}"
    );
    // Nothing picked, nothing written.
    let plain = toml::to_string(&sample()).unwrap();
    assert!(!plain.contains("faces"), "{plain}");
    assert!(!plain.contains("containment"), "{plain}");
}

/// An operation's own spindle speed is taken, but not a stopped one.
#[test]
fn an_operation_speed_must_turn() {
    let mut j = sample();
    j.setups[0].operations[1].passes.rpm = Some(12000);
    j.validate().unwrap();
    j.setups[0].operations[1].passes.rpm = Some(0);
    assert!(matches!(j.validate(), Err(JobError::BadValue { .. })));
}

/// The default stepovers: a quarter of a square end's width for parallel, the
/// tolerance's cusp for a round one, and 0.6 of the tool for clearing.
#[test]
fn stepovers_default_from_the_tool() {
    let j = sample();
    let mut op = j.setups[0].operations[1].clone();
    let tool = |kind, diameter, corner| ToolSpec {
        kind,
        diameter,
        corner,
        ..j.tools["rough-6-flat"].clone()
    };
    op.strategy = StrategySpec::Parallel { angle: 0.0 };
    assert_eq!(
        default_stepover(&op, &tool(ToolKind::Flat, 6.35, 0.0), 0.05),
        Some(1.588)
    );
    // r = 3.175: 2·√(3.175² − 3.125²) / √2.
    assert_eq!(
        default_stepover(&op, &tool(ToolKind::Ball, 6.35, 0.0), 0.05),
        Some(0.794)
    );
    op.strategy = StrategySpec::PocketClearing {
        min_ring_length: 3.0,
        conventional: false,
        flat_areas: true,
    };
    let clearing = default_stepover(&op, &tool(ToolKind::Flat, 6.35, 0.0), 0.05).unwrap();
    assert!((clearing - 3.81).abs() < 1e-12);
    op.strategy = crate::testing::drilling(None);
    assert_eq!(
        default_stepover(&op, &tool(ToolKind::Drill, 6.0, 0.0), 0.05),
        None
    );
}

fn preset_tool() -> ToolSpec {
    toml::from_str(FULL_TOOL).unwrap()
}

/// Choosing a preset copies what it has into the operation and records it; a
/// preset with only some values leaves the others as they were.
#[test]
fn a_preset_sets_only_what_it_has() {
    let tool = preset_tool();
    let mut op = sample().setups[0].operations[0].clone();
    op.apply_preset(tool.preset("Roughing").unwrap());
    assert_eq!(op.preset.as_deref(), Some("Roughing"));
    assert_eq!(op.passes.rpm, Some(16000));
    assert_eq!(op.passes.feed, 2000.0);
    assert_eq!(op.linking.plunge_feed, 400.0);
    assert_eq!(op.linking.ramp_feed, Some(700.0));
    assert_eq!(op.passes.stepover, 2.5);
    assert_eq!(op.stepdown(), Some(3.0));
    assert_eq!(op.passes.stock_to_leave.radial, 0.3);

    op.apply_preset(tool.preset("Finishing").unwrap());
    assert_eq!(op.preset.as_deref(), Some("Finishing"));
    assert_eq!(op.passes.stepover, 0.5);
    assert_eq!(op.passes.stock_to_leave, StockToLeave::default());
    // Finishing has no feeds or speed, so Roughing's stay.
    assert_eq!(op.passes.feed, 2000.0);
    assert_eq!(op.passes.rpm, Some(16000));
}

/// A preset's stepdown is how deep its bit may cut full width. It does not
/// set the depth of a strategy that holds the tool's load, which cuts as
/// deep as its flutes allow: it sets how deep a lap of its slots and helixes
/// goes, and, for 3D adaptive, its load, the width at which its stepdown
/// takes the same cross-section, and its fine stepdown ([decision 0064]). A job saved with its
/// settings reads them as they were, whatever its preset says.
///
/// [decision 0064]: ../../../../docs/decisions/0064-how-deep-and-how-wide-adaptive-cuts.md
#[test]
fn a_presets_stepdown_does_not_set_a_load_strategys_depth() {
    let tool = preset_tool();
    let mut op = sample().setups[0].operations[0].clone();
    op.strategy = StrategySpec::named("adaptive").unwrap();
    op.passes.stepdown = Some(12.0);
    op.expressions
        .insert("passes.stepdown".into(), "tool_fluteLength * 0.75".into());
    let roughing = tool.preset("Roughing").unwrap();
    op.apply_preset(roughing);
    assert_eq!(op.stepdown(), Some(12.0));
    assert!(op.expressions.contains_key("passes.stepdown"));
    assert_eq!(op.linking.ramp_stepdown, roughing.stepdown);
    let given = |setting: &str| op.expressions.get(setting).map(String::as_str);
    assert_eq!(
        given("passes.stepover"),
        Some("Math.min(tool_diameter * 3mm / maximumStepdown; tool_diameter * 0.4)")
    );
    assert_eq!(
        given("passes.fine_stepdown"),
        Some("Math.min(3mm; maximumStepdown / 2)")
    );
    assert_eq!(
        full_width(1.5875)[0],
        "Math.min(tool_diameter * 1.5875mm / maximumStepdown; tool_diameter * 0.4)"
    );

    // A saved adaptive operation that names its preset reads its own
    // numbers, and no expression it did not save.
    let text = SAMPLE.replace(
        "strategy = \"pocket-clearing\"",
        "strategy = \"adaptive\"\npreset = \"Roughing\"",
    );
    let j: Job = toml::from_str(&text).unwrap();
    let op = &j.setups[0].operations[0];
    assert_eq!((op.stepdown(), op.passes.stepover), (Some(2.0), 3.0));
    assert!(op.expressions.is_empty() && op.linking.ramp_stepdown.is_none());
    assert!(op.passes.fine_stepdown.is_none());
}

#[test]
fn a_pick_must_be_on_the_setup_and_a_point() {
    let mut j = picked();
    j.setups[0].operations[1].boundary.kind = Boundary::Selection;
    j.setups[0].operations[1].selection.faces[0].model = "elsewhere".into();
    assert!(matches!(
        j.validate(),
        Err(JobError::PickedFromOtherModel { model, .. }) if model == "elsewhere"
    ));
    let mut j = picked();
    if let Origin::Point { point, .. } = &mut j.setups[0].origin {
        point.at[1] = f64::NAN;
    }
    assert!(matches!(j.validate(), Err(JobError::BadPick { .. })));
}

#[test]
fn renaming_a_model_carries_its_picks() {
    let mut j = picked();
    j.rename_model_refs("part", "bracket");
    let s = &j.setups[0];
    assert!(matches!(&s.origin, Origin::Point { point, .. } if point.model == "bracket"));
    assert!(
        s.operations[1]
            .selection
            .iter()
            .all(|r| r.model == "bracket")
    );
    j.rename_model_refs("nothing", "else");
    assert_eq!(
        j.setups[0].operations[1].selection.faces[0].model,
        "bracket"
    );
}

/// A model is named by the layouts it is a part of, the setups that name it
/// and by stocks of either kind placed against it: renaming it renames it in
/// all of them, and while any names it, it is in use.
#[test]
fn renaming_a_model_carries_its_setups_and_stocks() {
    let mut j = picked();
    j.setups[0].models = vec!["part".into()];
    j.layouts[0].stocks.push(StockDef {
        expressions: Default::default(),
        name: "board".into(),
        material: None,
        spec: StockSpec::FixedBox(FixedBox {
            models: vec!["part".into()],
            ..FixedBox::centred([10.0, 10.0, 10.0])
        }),
    });
    j.layouts[0].stocks.push(StockDef {
        expressions: Default::default(),
        name: "around".into(),
        material: None,
        spec: StockSpec::AroundModels {
            models: vec!["part".into()],
            margin: [1.0; 3],
            below: 0.0,
        },
    });
    assert_eq!(
        j.model_users("part"),
        [
            "layout 'block'",
            "stock 'board' of layout 'block'",
            "stock 'around' of layout 'block'",
            "setup 'top'"
        ]
    );
    j.rename_model_refs("part", "bracket");
    assert!(j.model_users("part").is_empty());
    assert_eq!(j.setups[0].models, ["bracket"]);
    assert!(j.layouts[0].models().eq(["bracket"]));
    for s in &j.layouts[0].stocks[1..] {
        assert_eq!(s.spec.models(), ["bracket"]);
    }
}

#[test]
fn an_origin_keeps_its_kind_when_its_offset_changes() {
    let o = picked().setups[0].origin.clone();
    assert_eq!(o.offset(), [0.0, 0.0, 1.0]);
    let moved = o.clone().with_offset([1.0, 2.0, 3.0]);
    assert_eq!(moved.offset(), [1.0, 2.0, 3.0]);
    assert!(matches!(moved, Origin::Point { .. }));
}

/// A profile and a pocket read from a job, take a preset's stepdown, and are
/// written back the same. A V-bit profiles only on the line, and pockets
/// nothing.
#[test]
fn profiles_and_pockets_read_and_write_back() {
    let text = SAMPLE.replace(
        "strategy = \"parallel\"",
        "strategy = \"profile\"\nside = \"inside\"\nconventional = true",
    );
    // A profile has no angle.
    let text = text.replace("angle = 90.0\n", "");
    let mut j: Job = toml::from_str(&text).unwrap();
    j.validate().unwrap();
    assert_eq!(
        j.setups[0].operations[1].strategy,
        StrategySpec::Profile {
            side: ProfileSide::Inside,
            conventional: true,
        }
    );
    let again: Job = toml::from_str(&toml::to_string(&j).unwrap()).unwrap();
    assert_eq!(again, j);

    let op = &mut j.setups[0].operations[1];
    op.strategy = StrategySpec::Profile {
        side: ProfileSide::default(),
        conventional: false,
    };
    let text = toml::to_string(&j).unwrap();
    assert!(!text.contains("side ="), "outside is the default: {text}");
    assert!(!text.contains("conventional"), "{text}");

    let op = &mut j.setups[0].operations[1];
    op.strategy = StrategySpec::Pocket {
        conventional: false,
    };
    let deep = Preset {
        name: "Deep".into(),
        stepdown: Some(3.0),
        ..Preset::default()
    };
    // Straight to the bottom stays so; multiple depths take the preset's.
    op.apply_preset(&deep);
    assert_eq!(op.stepdown(), None);
    op.passes.stepdown = Some(1.0);
    op.apply_preset(&deep);
    assert_eq!(op.stepdown(), Some(3.0));
    op.passes.stepdown = Some(0.0);
    assert!(matches!(j.validate(), Err(JobError::BadValue { .. })));
    j.setups[0].operations[1].passes.stepdown = None;

    j.tools.insert("v".into(), vbit());
    let op = &mut j.setups[0].operations[1];
    op.tool = Some("v".into());
    op.passes.stock_to_leave = Default::default();
    op.strategy = StrategySpec::Pocket {
        conventional: false,
    };
    assert!(matches!(j.validate(), Err(JobError::WrongTool { .. })));
    j.setups[0].operations[1].strategy = StrategySpec::Profile {
        side: ProfileSide::Outside,
        conventional: false,
    };
    assert!(matches!(j.validate(), Err(JobError::WrongTool { .. })));
    j.setups[0].operations[1].strategy = StrategySpec::Profile {
        side: ProfileSide::On,
        conventional: false,
    };
    j.validate().unwrap();
}

/// A 2D operation cuts round an outline, the silhouette unless the picks are
/// chosen; a 3D one is kept to a boundary. Each strategy uses one or neither,
/// never both.
#[test]
fn a_2d_operation_has_an_outline_and_a_3d_one_a_boundary() {
    assert_eq!(Outline::default(), Outline::Silhouette);
    let text = toml::to_string(&sample()).unwrap();
    assert!(!text.contains("outline"), "{text}");
    let strategies = [
        StrategySpec::Parallel { angle: 0.0 },
        StrategySpec::PocketClearing {
            min_ring_length: 3.0,
            conventional: false,
            flat_areas: true,
        },
        StrategySpec::Profile {
            side: ProfileSide::Outside,
            conventional: false,
        },
        StrategySpec::Pocket {
            conventional: false,
        },
        StrategySpec::Face {
            angle: 0.0,
            direction: FaceDirection::BothWays,
            pass_extension: None,
            stock_offset: 0.0,
            padding_left: 0.0,
            padding_right: 0.0,
            padding_front: 0.0,
            padding_back: 0.0,
        },
        crate::testing::drilling(None),
    ];
    for s in strategies {
        let u = s.uses();
        assert!(!(u.boundary && u.outline), "{}", s.name());
        let flat = matches!(
            s,
            StrategySpec::Profile { .. } | StrategySpec::Pocket { .. }
        );
        assert_eq!(u.outline, flat, "{}", s.name());
    }
}

/// Multiple depths are one setting every operation has, used as its strategy
/// says: roughing always cuts in levels, and without a stepdown is refused; 2D
/// cutting and facing go straight to the bottom unless asked, and a new one
/// starts so; finishing and drilling have none, whatever is written.
#[test]
fn multiple_depths_are_shared_and_used_as_the_strategy_says() {
    let mut j = sample();
    let rough = &mut j.setups[0].operations[0];
    assert_eq!(rough.strategy.uses().depths, Depths::Required);
    rough.passes.stepdown = None;
    assert!(matches!(j.validate(), Err(JobError::NoStepdown { .. })));

    let mut j = sample();
    let finish = &mut j.setups[0].operations[1];
    assert_eq!(finish.strategy.uses().depths, Depths::None);
    finish.passes.stepdown = Some(0.0);
    assert_eq!(finish.stepdown(), None, "not read");
    j.validate().unwrap();

    for (s, starts) in [
        (StrategySpec::Parallel { angle: 0.0 }, None),
        (
            StrategySpec::PocketClearing {
                min_ring_length: 3.0,
                conventional: false,
                flat_areas: true,
            },
            Some(2.0),
        ),
        // A 2D contour and a 2D pocket start with multiple depths off.
        (
            StrategySpec::Profile {
                side: ProfileSide::Outside,
                conventional: false,
            },
            None,
        ),
        (
            StrategySpec::Pocket {
                conventional: false,
            },
            None,
        ),
        (
            StrategySpec::Face {
                angle: 0.0,
                direction: FaceDirection::BothWays,
                pass_extension: None,
                stock_offset: 0.0,
                padding_left: 0.0,
                padding_right: 0.0,
                padding_front: 0.0,
                padding_back: 0.0,
            },
            None,
        ),
        (crate::testing::drilling(None), None),
    ] {
        assert_eq!(s.default_stepdown(), starts, "{}", s.name());
    }
}

/// A new 2D contour and 2D pocket start to the bottom in one pass, with no
/// stepdown expression to put levels back; the pocket leaving half a
/// millimetre each way, as roughing; the contour straight down onto its lead.
/// A job file that leaves the entry out still reads as it did.
#[test]
fn new_2d_contours_and_pockets_start_in_one_pass() {
    use crate::job::{Entry, StockToLeave};
    let contour = Operation::new(
        "contour",
        StrategySpec::Profile {
            side: ProfileSide::Outside,
            conventional: false,
        },
    );
    assert_eq!(contour.passes.stepdown, None);
    assert!(!contour.expressions.contains_key("passes.stepdown"));
    assert_eq!(contour.linking.entry, Some(Entry::Plunge));
    assert_eq!(contour.passes.stock_to_leave, StockToLeave::default());

    let pocket = Operation::new(
        "pocket",
        StrategySpec::Pocket {
            conventional: false,
        },
    );
    assert_eq!(pocket.passes.stepdown, None);
    assert!(!pocket.expressions.contains_key("passes.stepdown"));
    assert_eq!(pocket.linking.entry, None);
    assert_eq!(
        pocket.passes.stock_to_leave,
        StockToLeave {
            radial: 0.5,
            axial: 0.5
        }
    );

    // Roughing still starts in levels, with its expression.
    let adaptive = Operation::new("rough", StrategySpec::named("adaptive").unwrap());
    assert!(adaptive.passes.stepdown.is_some());
    assert!(adaptive.expressions.contains_key("passes.stepdown"));
    assert_eq!(Linking::default().entry, None);
}

/// Facing reads with its defaults, both ways at the bottom alone, writes
/// back only what differs from them. A ball end mill or a
/// V-bit cannot face flat; a pass extension below zero is refused.
#[test]
fn facing_reads_with_its_defaults() {
    let text = SAMPLE
        .replace(
            "strategy = \"pocket-clearing\"\ntool = \"rough-6-flat\"",
            "strategy = \"face\"\ntool = \"rough-6-flat\"",
        )
        .replace("passes = { stepdown = 2.0, ", "passes = { ");
    let mut j: Job = toml::from_str(&text).unwrap();
    j.validate().unwrap();
    let face = StrategySpec::Face {
        angle: 0.0,
        direction: FaceDirection::BothWays,
        pass_extension: None,
        stock_offset: 0.0,
        padding_left: 0.0,
        padding_right: 0.0,
        padding_front: 0.0,
        padding_back: 0.0,
    };
    assert_eq!(j.setups[0].operations[0].strategy, face);
    let written = toml::to_string(&j).unwrap();
    assert!(!written.contains("direction"), "{written}");
    assert!(!written.contains("pass_extension"), "{written}");
    let again: Job = toml::from_str(&written).unwrap();
    assert_eq!(again, j);

    let op = &mut j.setups[0].operations[0];
    assert_eq!(op.stepdown(), None);
    op.strategy = StrategySpec::Face {
        angle: 0.0,
        direction: FaceDirection::Climb,
        pass_extension: None,
        stock_offset: 0.0,
        padding_left: 0.0,
        padding_right: 0.0,
        padding_front: 0.0,
        padding_back: 0.0,
    };
    op.passes.stepdown = Some(1.0);
    assert_eq!(op.stepdown(), Some(1.0));
    let written = toml::to_string(&j).unwrap();
    assert!(written.contains("direction = \"climb\""), "{written}");
    assert!(written.contains("stepdown = 1.0"), "{written}");
    assert_eq!(toml::from_str::<Job>(&written).unwrap(), j);

    let rough = j.tools["rough-6-flat"].clone();
    let op = &mut j.setups[0].operations[0];
    // 0.7 of the flat of the end.
    let over = default_stepover(op, &rough, 0.01).unwrap();
    assert!((over - 0.7 * rough.diameter).abs() < 1e-9, "{over}");
    let ball = j.tools["finish-4-ball"].clone();
    assert!(op.cannot_use(&ball).is_some());
    op.strategy = StrategySpec::Face {
        angle: 0.0,
        direction: FaceDirection::BothWays,
        pass_extension: Some(-1.0),
        stock_offset: 0.0,
        padding_left: 0.0,
        padding_right: 0.0,
        padding_front: 0.0,
        padding_back: 0.0,
    };
    assert!(j.validate().is_err());
}

/// A facing's padding is written side by side only where it is not nought,
/// read back the same, negative too, and refused where it is not a number.
#[test]
fn facing_padding_is_written_only_where_set() {
    let text = SAMPLE.replace(
        "strategy = \"pocket-clearing\"\ntool = \"rough-6-flat\"",
        "strategy = \"face\"\ntool = \"rough-6-flat\"",
    );
    let mut j: Job = toml::from_str(&text).unwrap();
    let written = toml::to_string(&j).unwrap();
    assert!(!written.contains("padding"), "{written}");
    let StrategySpec::Face {
        padding_right,
        padding_front,
        ..
    } = &mut j.setups[0].operations[0].strategy
    else {
        panic!("not a facing");
    };
    *padding_right = 10.0;
    *padding_front = -5.0;
    j.validate().unwrap();
    let written = toml::to_string(&j).unwrap();
    assert!(written.contains("padding_right = 10.0"), "{written}");
    assert!(written.contains("padding_front = -5.0"), "{written}");
    assert!(!written.contains("padding_left"), "{written}");
    assert!(!written.contains("padding_back"), "{written}");
    assert_eq!(toml::from_str::<Job>(&written).unwrap(), j);
    if let StrategySpec::Face { padding_back, .. } = &mut j.setups[0].operations[0].strategy {
        *padding_back = f64::NAN;
    }
    let refused = j.validate().unwrap_err().to_string();
    assert!(refused.contains("padding_back"), "{refused}");
}

/// Pocket clearing reads with its defaults, and is written back with them left
/// out; a new one starts from them.
#[test]
fn pocket_clearing_reads_with_its_defaults() {
    let j: Job = toml::from_str(SAMPLE).unwrap();
    let clearing = StrategySpec::PocketClearing {
        min_ring_length: 3.0,
        conventional: false,
        flat_areas: true,
    };
    assert_eq!(j.setups[0].operations[0].strategy, clearing);
    assert_eq!(StrategySpec::named("pocket-clearing"), Some(clearing));
    let written = toml::to_string(&j).unwrap();
    assert!(!written.contains("conventional"), "{written}");
    assert!(!written.contains("flat_areas"), "{written}");
    assert_eq!(toml::from_str::<Job>(&written).unwrap(), j);

    let set = SAMPLE.replace(
        "strategy = \"pocket-clearing\"\n",
        "strategy = \"pocket-clearing\"\nconventional = true\nflat_areas = false\n",
    );
    let j: Job = toml::from_str(&set).unwrap();
    assert_eq!(
        j.setups[0].operations[0].strategy,
        StrategySpec::PocketClearing {
            min_ring_length: 3.0,
            conventional: true,
            flat_areas: false,
        }
    );
    assert_eq!(
        toml::from_str::<Job>(&toml::to_string(&j).unwrap()).unwrap(),
        j
    );
}

/// Every strategy is found by the name a job file gives it, as a file that gives
/// none of its parameters has it; nothing else is.
#[test]
fn every_strategy_is_named() {
    for name in [
        "parallel",
        "scallop",
        "contour",
        "flat",
        "spiral",
        "radial",
        "morphed-spiral",
        "pocket-clearing",
        "adaptive",
        "profile",
        "pocket",
        "face",
        "drill",
        "bore",
        "circular",
        "slot",
        "trace",
        "chamfer-2d",
        "engrave",
        "adaptive-2d",
        "thread",
    ] {
        let spec = StrategySpec::named(name).unwrap();
        assert_eq!(spec.name(), name);
    }
    assert_eq!(
        StrategySpec::named("radial"),
        Some(StrategySpec::Radial {
            centre: None,
            inner_radius: 0.0,
            outer_radius: 0.0,
            angle_from: 0.0,
            angle_to: 360.0,
            direction: RadialDirection::BothWays,
            slope_from: 0.0,
            slope_to: 90.0,
        })
    );
    assert_eq!(StrategySpec::named("zlevel-rough"), None);
}

/// A bore and a circular read with their defaults, picked faces their holes,
/// write back only what differs, and refuse what cannot be cut: a bore's pitch
/// or angle, the number of passes, a drill or a V-bit, a height from the
/// selection.
#[test]
fn bore_and_circular_read_and_write_back() {
    let finish = "strategy = \"parallel\"\ntool = \"finish-4-ball\"\nangle = 90.0\n";
    let picked =
        "selection = { faces = [{ model = \"part\", index = 3, at = [1.0, 2.0, 3.0] }] }\n";
    let bore_own = "use_ramp_angle = false\nramp_angle = 3.0\npitch = 0.5\n\
                    multiple_passes = true\nstepovers = 3\nconventional = true\n\
                    repeat = true\nlead_to_center = true\n";
    let circular_own = "multiple_passes = true\nstepovers = 4\nconventional = true\n\
                        repeat = true\neven_stepdowns = true\nlead_to_center = true\n";
    for (name, own) in [("bore", bore_own), ("circular", circular_own)] {
        let plain = SAMPLE.replace(
            finish,
            &format!("strategy = \"{name}\"\ntool = \"rough-6-flat\"\n{picked}"),
        );
        let j: Job = toml::from_str(&plain).unwrap();
        j.validate().unwrap();
        let op = &j.setups[0].operations[1];
        assert_eq!(op.strategy, StrategySpec::named(name).unwrap());
        assert!(op.cuts_selection());
        assert_eq!(op.strategy.uses().holes, Some(Holes::Walls));
        let written = toml::to_string(&j).unwrap();
        for key in [
            "use_ramp_angle",
            "ramp_angle",
            "pitch",
            "multiple_passes",
            "stepovers",
            "conventional",
            "repeat",
            "even_stepdowns",
            "lead_to_center",
        ] {
            assert!(!written.contains(&format!("\n{key} =")), "{key}: {written}");
        }
        assert_eq!(toml::from_str::<Job>(&written).unwrap(), j);

        // Every setting of its own, as written, reads back.
        let set: Job = toml::from_str(&plain.replace(picked, &format!("{picked}{own}"))).unwrap();
        set.validate().unwrap();
        assert_ne!(
            set.setups[0].operations[1].strategy,
            j.setups[0].operations[1].strategy
        );
        let written = toml::to_string(&set).unwrap();
        assert_eq!(toml::from_str::<Job>(&written).unwrap(), set);

        let refused = |to: &str| {
            let j: Job = toml::from_str(&plain.replace(picked, &format!("{picked}{to}"))).unwrap();
            assert!(j.validate().is_err(), "{name}: {to} should be refused");
        };
        let fine = |to: &str| {
            let j: Job = toml::from_str(&plain.replace(picked, &format!("{picked}{to}"))).unwrap();
            assert!(j.validate().is_ok(), "{name}: {to} is not read");
        };
        refused("multiple_passes = true\nstepovers = 0\n");
        fine("stepovers = 0\n");
        if name == "bore" {
            refused("ramp_angle = 90.0\n");
            refused("use_ramp_angle = false\npitch = 0.0\n");
            fine("pitch = 0.0\n");
        }
        refused("heights = { bottom = { ref = \"selection\" } }\n");
        // A drill only drills, and a V-bit's width changes with depth.
        let mut drilled = j.clone();
        drilled.tools.get_mut("rough-6-flat").unwrap().kind = ToolKind::Drill;
        assert!(matches!(
            drilled.validate(),
            Err(JobError::WrongTool { .. })
        ));
        let mut v = j.clone();
        v.tools.insert("v".into(), vbit());
        v.tools.get_mut("v").unwrap().number = 5;
        v.setups[0].operations[1].tool = Some("v".into());
        assert!(matches!(v.validate(), Err(JobError::WrongTool { .. })));
    }
    // A new bore goes down its helix at 2°; a new circular steps down a
    // millimetre a level.
    let bore = StrategySpec::named("bore").unwrap();
    let StrategySpec::Bore {
        use_ramp_angle,
        ramp_angle,
        pitch,
        multiple_passes,
        stepovers,
        ..
    } = bore
    else {
        unreachable!("a bore is a bore")
    };
    assert!(use_ramp_angle && !multiple_passes);
    assert_eq!((ramp_angle, pitch, stepovers), (2.0, 1.0, 2));
    assert_eq!(bore.uses().depths, Depths::None);
    assert_eq!(bore.default_stepdown(), None);
    let circular = StrategySpec::named("circular").unwrap();
    assert_eq!(circular.uses().depths, Depths::Optional);
    assert_eq!(Operation::new("c", circular).passes.stepdown, Some(1.0));
    assert!(bore.uses().finishing && !circular.uses().finishing);
    assert!(bore.uses().leads && circular.uses().leads);
    // Neither ramps nor stays down.
    assert!(!bore.uses().ramp && !circular.uses().ramp);
    assert!(!bore.uses().stay_down && !circular.uses().stay_down);
    // Their stepover, half the tool, and straight leads a twentieth of it,
    // follow the tool.
    for s in [bore, circular] {
        let e = s.default_expressions(StandIn::WOOD);
        assert!(
            e.contains(&("passes.stepover", "tool_diameter * 0.5".to_string())),
            "{e:?}"
        );
        assert!(
            e.contains(&("linking.leads.straight", "tool_diameter * 0.05".to_string())),
            "{e:?}"
        );
        let mut op = Operation::new("round", s);
        let tool = sample().tools["rough-6-flat"].clone();
        assert!(op.work_out_expressions(Some(&tool), 0.01).faults.is_empty());
        assert_eq!(op.passes.stepover, 3.0);
        assert_eq!(op.linking.leads.unwrap().straight, Some(0.3));
    }
}

/// A thread mill for M12 x 1.75, one 60° tooth 9.14 mm across.
fn thread_mill() -> ToolSpec {
    toml::from_str(
        "kind = \"thread-mill\"\ndiameter = 9.14\npitch = 1.75\nnumber = 5\n\
         flute_length = 1.75\nshoulder_length = 22.0\nshank_diameter = 9.525\n",
    )
    .unwrap()
}

/// A thread mill reads and writes back, its profile 60° unless given; it needs
/// its pitch, a profile it can have, and cuts, seen from above, as its tooth's
/// lower flank: a flat at the root's radius, rising to its point at half the
/// pitch. It mills threads, and nothing else does.
#[test]
fn a_thread_mill_is_a_tooth_on_a_neck() {
    let t = thread_mill();
    assert_eq!(t.kind, ToolKind::ThreadMill);
    assert_eq!(t.kind.type_name(), "thread mill");
    assert_eq!(ToolKind::from_type_name("Thread Mill"), Some(t.kind));
    assert!(t.check().is_empty(), "{:?}", t.check());
    assert_eq!(t.thread_profile(), 60.0);
    // Its root, 6.108911 mm across.
    assert!((2.0 * t.thread_root_radius() - 6.108_911).abs() < 1e-6);
    let written = toml::to_string(&t).unwrap();
    assert!(written.contains("kind = \"thread-mill\""), "{written}");
    assert!(written.contains("pitch = 1.75"), "{written}");
    assert!(!written.contains("angle"), "{written}");
    assert_eq!(toml::from_str::<ToolSpec>(&written).unwrap(), t);
    // Its lower flank, as the simulator and the drop-cutter take it.
    let Cutter::Cone(cone) = t.build().unwrap() else {
        panic!("a thread mill cuts as a cone")
    };
    assert!((cone.tip() - t.thread_root_radius()).abs() < 1e-12);
    assert!((cone.max_radius() - 4.57).abs() < 1e-12);
    assert!((cone.height_at(4.57).unwrap() - 0.875).abs() < 1e-9);
    // Its pitch, and a profile it can have, are needed.
    let bad = |edit: &dyn Fn(&mut ToolSpec)| {
        let mut t = thread_mill();
        edit(&mut t);
        t.check().into_iter().map(|e| e.field).collect::<Vec<_>>()
    };
    assert_eq!(bad(&|t| t.pitch = None), ["pitch"]);
    assert_eq!(bad(&|t| t.pitch = Some(0.0)), ["pitch"]);
    assert_eq!(bad(&|t| t.angle = Some(180.0)), ["angle"]);
    assert!(bad(&|t| t.angle = Some(55.0)).is_empty());
    // Its pitch is an expression's `tool_threadPitch`.
    let op = Operation::new("t", StrategySpec::named("thread").unwrap());
    let v = |name: &str, tool: &ToolSpec| op.expression_value(name, Some(tool), 0.01);
    assert_eq!(
        v("tool_threadPitch", &t),
        Some(crate::job::expr::Value::length(1.75))
    );
    assert_eq!(
        v("tool_type", &t),
        Some(crate::job::expr::Value::Text("thread mill".into()))
    );
    assert_eq!(v("tool_threadPitch", &vbit()), None);
}

/// A thread reads with its defaults, its holes picked by their walls, writes
/// back only what differs, reads back its own settings, refuses what it cannot
/// cut (anything but a thread mill, a pitch of nothing, no stepovers), and a
/// new one starts with the tool's pitch, no offset, right hand, climbing, one
/// pass, helical leads from the centre, lifting to the retract height between
/// holes. A thread mill cuts nothing else.
#[test]
fn thread_reads_and_writes_back() {
    let finish = "strategy = \"parallel\"\ntool = \"finish-4-ball\"\nangle = 90.0\n";
    let picked =
        "selection = { faces = [{ model = \"part\", index = 3, at = [1.0, 2.0, 3.0] }] }\n";
    let plain = SAMPLE.replace(
        finish,
        &format!("strategy = \"thread\"\ntool = \"mill\"\n{picked}"),
    );
    let with = |own: &str| -> Job {
        let mut j: Job = toml::from_str(&plain.replace(picked, &format!("{picked}{own}"))).unwrap();
        j.tools.insert("mill".into(), thread_mill());
        j
    };
    let j = with("");
    j.validate().unwrap();
    let op = &j.setups[0].operations[1];
    assert_eq!(
        op.strategy,
        StrategySpec::Thread {
            pitch: 1.0,
            pitch_diameter_offset: 0.0,
            hand: ThreadHand::Right,
            conventional: false,
            multiple_passes: false,
            stepovers: 2,
            helical_leads: true,
            lead_to_center: true,
        }
    );
    assert!(op.cuts_selection());
    assert_eq!(op.strategy.uses().holes, Some(Holes::Walls));
    // The operation's own; its tool's pitch is the tool's.
    let alone = toml::to_string(op).unwrap();
    for key in [
        "pitch",
        "pitch_diameter_offset",
        "hand",
        "conventional",
        "multiple_passes",
        "stepovers",
        "helical_leads",
        "lead_to_center",
    ] {
        assert!(!alone.contains(&format!("{key} =")), "{key}: {alone}");
    }
    let written = toml::to_string(&j).unwrap();
    assert_eq!(toml::from_str::<Job>(&written).unwrap(), j);

    let own = "pitch = 1.5\npitch_diameter_offset = 0.4\nhand = \"left\"\nconventional = true\n\
               multiple_passes = true\nstepovers = 3\nhelical_leads = false\n\
               lead_to_center = false\n";
    let set = with(own);
    set.validate().unwrap();
    assert_eq!(
        set.setups[0].operations[1].strategy,
        StrategySpec::Thread {
            pitch: 1.5,
            pitch_diameter_offset: 0.4,
            hand: ThreadHand::Left,
            conventional: true,
            multiple_passes: true,
            stepovers: 3,
            helical_leads: false,
            lead_to_center: false,
        }
    );
    let written = toml::to_string(&set).unwrap();
    assert_eq!(toml::from_str::<Job>(&written).unwrap(), set);

    for refused in [
        "pitch = 0.0\n",
        "pitch = -1.0\n",
        "multiple_passes = true\nstepovers = 0\n",
    ] {
        assert!(with(refused).validate().is_err(), "{refused}");
    }
    with("stepovers = 0\n").validate().unwrap();
    assert!(
        toml::from_str::<Job>(&plain.replace(picked, &format!("{picked}hand = \"up\"\n"))).is_err()
    );
    // Anything but a thread mill is refused, and a thread mill cuts nothing
    // but a thread.
    let mut flat = j.clone();
    flat.setups[0].operations[1].tool = Some("rough-6-flat".into());
    assert!(matches!(flat.validate(), Err(JobError::WrongTool { .. })));
    let mut milled = sample();
    milled.tools.insert("mill".into(), thread_mill());
    milled.setups[0].operations[1].tool = Some("mill".into());
    assert!(matches!(milled.validate(), Err(JobError::WrongTool { .. })));

    // A new thread.
    let new = Operation::new("t", StrategySpec::named("thread").unwrap());
    assert_eq!(new.passes.stepdown, None);
    assert_eq!(new.passes.stepover, 1.0);
    assert_eq!(new.linking.retraction, Retraction::Full);
    assert_eq!(
        new.expressions.get("pitch").map(String::as_str),
        Some("tool_type == 'thread mill' ? tool_threadPitch : 1mm")
    );
    let uses = new.strategy.uses();
    assert_eq!(uses.depths, Depths::None);
    assert_eq!(uses.stock_to_leave, Leave::None);
    assert!(uses.leads && !uses.ramp && !uses.stay_down && !uses.boundary);
    let mut new = new;
    new.tool = Some("mill".into());
    assert!(
        new.work_out_expressions(Some(&thread_mill()), 0.01)
            .faults
            .is_empty()
    );
    let StrategySpec::Thread { pitch, .. } = new.strategy else {
        unreachable!("a thread is a thread")
    };
    assert_eq!(pitch, 1.75);
    assert_eq!(new.linking.leads.unwrap().straight, Some(0.457));
}

/// A slot and a trace read with their defaults, cut what is picked, write
/// back only what differs, and refuse what cannot be cut: a V-bit in a slot or
/// beside a curve, a negative backoff, a maximum angle that is no angle, no
/// levels above a curve with multiple depths.
#[test]
fn slot_and_trace_read_and_write_back() {
    let finish = "strategy = \"parallel\"\ntool = \"finish-4-ball\"\nangle = 90.0\n";
    let picked =
        "selection = { edges = [{ model = \"part\", index = 3, at = [1.0, 2.0, 3.0] }] }\n";
    let slot_own = "ramp_clearance_height = 1.0\nbackoff_distance = 0.5\nrepeat = true\npreserve_order = true\n";
    let trace_own = "compensation = \"left\"\naxial_offset = -0.2\npass_extension = 1.0\n\
                     max_angle = 45.0\nstepdowns = 3\norder = \"by-area\"\nboth_ways = true\n\
                     repeat = true\npreserve_order = true\nkeep_tool_down = true\n\
                     lead_in = true\nlead_out = true\n";
    for (name, own) in [("slot", slot_own), ("trace", trace_own)] {
        let plain = SAMPLE.replace(
            finish,
            &format!("strategy = \"{name}\"\ntool = \"rough-6-flat\"\n{picked}"),
        );
        let j: Job = toml::from_str(&plain).unwrap();
        j.validate().unwrap();
        let op = &j.setups[0].operations[1];
        assert_eq!(op.strategy, StrategySpec::named(name).unwrap());
        assert!(op.cuts_selection());
        assert!(op.strategy.uses().curves.is_some());
        let written = toml::to_string(&j).unwrap();
        for key in [
            "backoff_distance",
            "ramp_clearance_height",
            "repeat",
            "preserve_order",
            "compensation",
            "axial_offset",
            "pass_extension",
            "max_angle",
            "stepdowns",
            "order",
            "both_ways",
            "keep_tool_down",
            "lead_in",
            "lead_out",
        ] {
            assert!(!written.contains(&format!("\n{key} =")), "{key}: {written}");
        }
        assert_eq!(toml::from_str::<Job>(&written).unwrap(), j);

        // Every setting of its own, as written, reads back.
        let set: Job = toml::from_str(&plain.replace(picked, &format!("{picked}{own}"))).unwrap();
        set.validate().unwrap();
        assert_ne!(
            set.setups[0].operations[1].strategy,
            j.setups[0].operations[1].strategy
        );
        let written = toml::to_string(&set).unwrap();
        assert_eq!(toml::from_str::<Job>(&written).unwrap(), set);

        let with = |to: &str| -> Job {
            toml::from_str(&plain.replace(picked, &format!("{picked}{to}"))).unwrap()
        };
        let refused = |to: &str| assert!(with(to).validate().is_err(), "{name}: {to}");
        let fine = |to: &str| assert!(with(to).validate().is_ok(), "{name}: {to}");
        if name == "slot" {
            refused("backoff_distance = -1.0\n");
            refused("ramp_clearance_height = -1.0\n");
        } else {
            refused("max_angle = 0.0\n");
            refused("max_angle = 91.0\n");
            fine("stepdowns = 0\n");
            let mut levels = with("stepdowns = 0\n");
            levels.setups[0].operations[1].passes.stepdown = Some(1.0);
            assert!(levels.validate().is_err(), "no levels above the curve");
            refused("axial_offset = nan\n");
        }
        // A V-bit cuts no slot's walls straight; it traces only on the curve.
        let mut v = j.clone();
        v.tools.insert("v".into(), vbit());
        v.tools.get_mut("v").unwrap().number = 5;
        v.setups[0].operations[1].tool = Some("v".into());
        if name == "slot" {
            assert!(matches!(v.validate(), Err(JobError::WrongTool { .. })));
        } else {
            v.validate().unwrap();
            if let StrategySpec::Trace { compensation, .. } =
                &mut v.setups[0].operations[1].strategy
            {
                *compensation = Compensation::Right;
            }
            assert!(matches!(v.validate(), Err(JobError::WrongTool { .. })));
        }
    }
    // Both start with multiple depths off; a slot ramps along itself from
    // 2.5 mm over the Top, without levels as far as a tenth of the tool there
    // and back, or three quarters of its flutes if that is less; a trace has
    // no ramp, no Top or Bottom, and starts with a full retraction and the
    // tool lifted between passes.
    let slot = Operation::new("s", StrategySpec::named("slot").unwrap());
    assert_eq!(slot.passes.stepdown, None);
    assert!(matches!(
        slot.strategy,
        StrategySpec::Slot {
            ramp_clearance_height: 2.5,
            ..
        }
    ));
    assert!((slot.ramp_stepdown(6.0) - 0.6).abs() < 1e-12);
    assert!((slot.ramp_stepdown_for(6.0, 0.4) - 0.3).abs() < 1e-12);
    let mut levels = slot.clone();
    levels.passes.stepdown = Some(1.5);
    assert_eq!(levels.ramp_stepdown_for(6.0, 20.0), 1.5);
    assert!(slot.strategy.uses().ramp && slot.entry().is_none());
    assert_eq!(slot.strategy.uses().stock_to_leave, Leave::Axial);
    let trace = Operation::new("t", StrategySpec::named("trace").unwrap());
    assert_eq!(trace.passes.stepdown, None);
    assert_eq!(trace.linking.retraction, Retraction::Full);
    assert_eq!(trace.stay_down(6.0), 0.0);
    let uses = trace.strategy.uses();
    assert!(!uses.ramp && uses.top.is_none() && uses.bottom.is_none());
    assert_eq!(uses.stock_to_leave, Leave::Axial);
    let mut kept = trace.clone();
    if let StrategySpec::Trace {
        keep_tool_down,
        compensation,
        ..
    } = &mut kept.strategy
    {
        *keep_tool_down = true;
        *compensation = Compensation::Left;
    }
    assert_eq!(kept.stay_down(6.0), 50.0);
    assert_eq!(kept.strategy.uses().stock_to_leave, Leave::Both);
    // A job file that leaves the retraction out reads it as every other
    // strategy's.
    assert_eq!(
        StrategySpec::named("trace").unwrap().fresh_retraction(),
        Retraction::Full
    );
}

/// `slot_width` is read and kept and does nothing (decision 0052): with slot
/// clearing on, a negative one refuses no adaptive clearing, and is written
/// back as it was read.
#[test]
fn a_slot_width_refuses_nothing_and_is_kept() {
    let text = SAMPLE
        .replacen(
            "strategy = \"parallel\"\n",
            "strategy = \"adaptive\"\nslot_clearing = true\nslot_width = -1.0\n",
            1,
        )
        .replace("angle = 90.0\n", "")
        .replace(
            "passes = { stepover = 0.4, feed = 2400.0 }",
            "passes = { stepover = 0.4, feed = 2400.0, stepdown = 1.0 }",
        );
    let j: Job = toml::from_str(&text).unwrap();
    j.validate().unwrap();
    let StrategySpec::Adaptive { slot_width, .. } = j.setups[0].operations[1].strategy else {
        panic!("{:?}", j.setups[0].operations[1].strategy);
    };
    assert_eq!(slot_width, -1.0);
    assert_eq!(
        toml::from_str::<Job>(&toml::to_string(&j).unwrap()).unwrap(),
        j
    );
}
/// A 2D chamfer and 2D adaptive read with their defaults, write back only
/// what differs, read back every setting of their own, and refuse what they
/// cannot cut: a chamfer anything but a cone, or one wider than its flank
/// reaches; 2D adaptive a cone. New ones start with their defaults.
#[test]
fn chamfer_2d_and_adaptive_2d_read_and_write_back() {
    let finish = "strategy = \"parallel\"
tool = \"finish-4-ball\"
angle = 90.0
";
    let picked = "selection = { edges = [{ model = \"part\", index = 3, at = [1.0, 2.0, 3.0] }] }
";
    let chamfer_own = "width = 0.5
tip_offset = 0.2
clearance = 0.6
                       finishing_overlap = 1.0
preserve_order = true
";
    let adaptive_own = "direction = \"conventional\"
min_cutting_radius = 0.6
                        even_stepdowns = true
order = \"by-area\"
slot_clearing = true
                        slot_width = 7.5
stay_down_level = 40.0
stay_down_clearance = 2.0
                        lift_height = 0.2
";
    for (name, tool, own) in [
        ("chamfer-2d", "v", chamfer_own),
        ("adaptive-2d", "rough-6-flat", adaptive_own),
    ] {
        let plain = SAMPLE.replace(
            finish,
            &format!(
                "strategy = \"{name}\"
tool = \"{tool}\"
{picked}"
            ),
        );
        let mut j: Job = toml::from_str(&plain).unwrap();
        j.tools.insert("v".into(), vbit());
        j.tools.get_mut("v").unwrap().number = 5;
        j.validate().unwrap();
        let op = &j.setups[0].operations[1];
        assert_eq!(op.strategy, StrategySpec::named(name).unwrap());
        assert_eq!(op.strategy.name(), name);
        let written = toml::to_string(&j).unwrap();
        for key in [
            "width",
            "tip_offset",
            "clearance",
            "finishing_overlap",
            "preserve_order",
            "direction",
            "min_cutting_radius",
            "even_stepdowns",
            "order",
            "slot_clearing",
            "slot_width",
            "stay_down_level",
            "stay_down_clearance",
            "lift_height",
        ] {
            assert!(
                !written.contains(&format!(
                    "
{key} ="
                )),
                "{key}: {written}"
            );
        }
        assert_eq!(toml::from_str::<Job>(&written).unwrap(), j);

        // Every setting of its own, as written, reads back.
        let mut set: Job =
            toml::from_str(&plain.replace(picked, &format!("{picked}{own}"))).unwrap();
        set.tools.clone_from(&j.tools);
        set.validate().unwrap();
        assert_ne!(
            set.setups[0].operations[1].strategy,
            j.setups[0].operations[1].strategy
        );
        let written = toml::to_string(&set).unwrap();
        assert_eq!(toml::from_str::<Job>(&written).unwrap(), set);

        let with = |to: &str| -> Job {
            let mut w: Job =
                toml::from_str(&plain.replace(picked, &format!("{picked}{to}"))).unwrap();
            w.tools.clone_from(&j.tools);
            w
        };
        let refused = |to: &str| assert!(with(to).validate().is_err(), "{name}: {to}");
        let wrong = |to: &str| {
            assert!(
                matches!(with(to).validate(), Err(JobError::WrongTool { .. })),
                "{name}: {to}"
            );
        };
        if name == "chamfer-2d" {
            refused(
                "width = -1.0
",
            );
            refused(
                "tip_offset = -0.1
",
            );
            refused(
                "clearance = -0.1
",
            );
            refused(
                "finishing_overlap = -1.0
",
            );
            // A 60° V-bit 6.35 mm across: a millimetre's tip offset puts its
            // flank 0.577 mm out, so 2.6 mm is as wide as it reaches.
            with(
                "width = 2.5
",
            )
            .validate()
            .unwrap();
            wrong(
                "width = 2.7
",
            );
        } else {
            refused(
                "stay_down_level = 101.0
",
            );
            refused(
                "min_cutting_radius = -1.0
",
            );
            refused(
                "lift_height = -1.0
",
            );
            // `slot_width` does nothing (decision 0052): no value of it
            // refuses one, slot clearing on or off.
            with(
                "slot_clearing = true
slot_width = -1.0
",
            )
            .validate()
            .unwrap();
        }
        // A 2D chamfer cuts only with a cone; 2D adaptive never.
        let mut other = j.clone();
        other.setups[0].operations[1].tool = Some(
            if name == "chamfer-2d" {
                "rough-6-flat"
            } else {
                "v"
            }
            .into(),
        );
        assert!(matches!(other.validate(), Err(JobError::WrongTool { .. })));
    }
    // A new chamfer: a full retraction, no stay-down, no ramp, Top or
    // Bottom, nothing to leave, a clearance a tenth of the tool; a millimetre's
    // tip offset and no width.
    let chamfer = Operation::new("c", StrategySpec::named("chamfer-2d").unwrap());
    assert_eq!(chamfer.passes.stepdown, None);
    assert_eq!(chamfer.linking.retraction, Retraction::Full);
    assert_eq!(chamfer.stay_down(6.0), 0.0);
    let uses = chamfer.strategy.uses();
    assert!(!uses.ramp && uses.top.is_none() && uses.bottom.is_none());
    assert_eq!(uses.stock_to_leave, Leave::None);
    assert_eq!(uses.curves, Some(Curves::Chamfered));
    assert_eq!(
        chamfer.expressions.get("clearance").map(String::as_str),
        Some("tool_diameter * 0.1")
    );
    assert!(matches!(
        chamfer.strategy,
        StrategySpec::Chamfer2d {
            width: 0.0,
            tip_offset: 1.0,
            ..
        }
    ));
    // A new 2D adaptive: Multiple Depths off, half a millimetre left each
    // way, lifted a fifth of a millimetre, its load and minimum cutting
    // radius from its tool, staying down only straight.
    let adaptive = Operation::new("a", StrategySpec::named("adaptive-2d").unwrap());
    assert_eq!(adaptive.passes.stepdown, None);
    assert!(!adaptive.expressions.contains_key("passes.stepdown"));
    assert_eq!(
        adaptive.passes.stock_to_leave,
        StockToLeave {
            radial: 0.5,
            axial: 0.5
        }
    );
    assert_eq!(
        adaptive
            .expressions
            .get("passes.stepover")
            .map(String::as_str),
        Some("tool_diameter * 0.4")
    );
    assert!(matches!(
        adaptive.strategy,
        StrategySpec::Adaptive2d {
            lift_height: 0.2,
            stay_down_level: 0.0,
            ..
        }
    ));
    let uses = adaptive.strategy.uses();
    assert!(uses.outline && uses.load && !uses.boundary);
    assert_eq!(uses.depths, Depths::Optional);
    assert_eq!(uses.links, Links::Own);
    assert_eq!(uses.entries, &[Entry::Helix, Entry::Plunge]);
}

/// An engraving reads with its defaults and writes back only what differs,
/// reads back its own settings, refuses what it cannot cut (anything but a
/// cone, a depth past the flank, a sharp corner angle past 180°), and a new
/// one starts with its defaults.
#[test]
fn engrave_reads_and_writes_back() {
    let finish = "strategy = \"parallel\"\ntool = \"finish-4-ball\"\nangle = 90.0\n";
    let picked =
        "selection = { edges = [{ model = \"part\", index = 3, at = [1.0, 2.0, 3.0] }] }\n";
    let plain = SAMPLE.replace(
        finish,
        &format!("strategy = \"engrave\"\ntool = \"v\"\n{picked}"),
    );
    let with = |own: &str| -> Job {
        let mut j: Job = toml::from_str(&plain.replace(picked, &format!("{picked}{own}"))).unwrap();
        j.tools.insert("v".into(), vbit());
        j.tools.get_mut("v").unwrap().number = 5;
        j
    };
    let j = with("");
    j.validate().unwrap();
    let op = &j.setups[0].operations[1];
    assert_eq!(
        op.strategy,
        StrategySpec::Engrave {
            depth: None,
            sharp_corner_angle: 165.0
        }
    );
    let written = toml::to_string(&j).unwrap();
    assert!(!written.contains("\ndepth ="), "{written}");
    assert!(!written.contains("sharp_corner_angle"), "{written}");
    assert_eq!(toml::from_str::<Job>(&written).unwrap(), j);

    let set = with("depth = 1.5\nsharp_corner_angle = 120.0\n");
    set.validate().unwrap();
    assert_eq!(
        set.setups[0].operations[1].strategy,
        StrategySpec::Engrave {
            depth: Some(1.5),
            sharp_corner_angle: 120.0
        }
    );
    let written = toml::to_string(&set).unwrap();
    assert_eq!(toml::from_str::<Job>(&written).unwrap(), set);

    assert!(with("depth = 0.0\n").validate().is_err());
    assert!(with("sharp_corner_angle = 181.0\n").validate().is_err());
    // A 60° V-bit 6.35 mm across reaches 5.5 mm down its flank.
    with("depth = 5.4\n").validate().unwrap();
    assert!(matches!(
        with("depth = 5.6\n").validate(),
        Err(JobError::WrongTool { .. })
    ));
    let mut flat = j.clone();
    flat.setups[0].operations[1].tool = Some("rough-6-flat".into());
    assert!(matches!(flat.validate(), Err(JobError::WrongTool { .. })));
    // The depth for the V: 0.95 of its flank.
    let v = vbit();
    let flank = (6.35 / 2.0) / 30f64.to_radians().tan();
    assert!((engrave_flank(&v).unwrap() - flank).abs() < 1e-9);
    assert!((engrave_depth(&v).unwrap() - 0.95 * flank).abs() < 1e-9);

    // A new engraving: Multiple Depths off, a full retraction, lifting
    // between passes, no ramp, Top or Bottom, nothing to leave, its picks the
    // shapes it engraves.
    let new = Operation::new("e", StrategySpec::named("engrave").unwrap());
    assert_eq!(new.passes.stepdown, None);
    assert_eq!(new.linking.retraction, Retraction::Full);
    assert_eq!(new.stay_down(6.0), 0.0);
    let uses = new.strategy.uses();
    assert!(!uses.ramp && uses.top.is_none() && uses.bottom.is_none());
    assert_eq!(uses.stock_to_leave, Leave::None);
    assert_eq!(uses.depths, Depths::Optional);
    assert_eq!(uses.curves, Some(Curves::Engraved));
    assert!(new.cuts_selection());
}

/// A project reads with its defaults, both ways with no axial offset on every
/// slope, writes back only what differs, starts on the part's silhouette with
/// the tool's centre in it, to the retract height between curves, with no
/// stepover; and refuses an axial offset that is no number, and its picks as
/// its boundary too, since they are its curves.
#[test]
fn project_reads_and_writes_back() {
    let finish = "strategy = \"parallel\"
tool = \"finish-4-ball\"
angle = 90.0
";
    let with = |own: &str| -> Job {
        toml::from_str(&SAMPLE.replace(
            finish,
            &format!(
                "strategy = \"project\"
tool = \"finish-4-ball\"
{own}"
            ),
        ))
        .unwrap()
    };
    let j = with("");
    j.validate().unwrap();
    assert_eq!(
        j.setups[0].operations[1].strategy,
        StrategySpec::Project {
            direction: ProjectDirection::BothWays,
            axial_offset: 0.0,
            slope_from: 0.0,
            slope_to: 90.0,
        }
    );
    let written = toml::to_string(&j).unwrap();
    for name in ["direction", "axial_offset", "slope_from", "slope_to"] {
        assert!(!written.contains(name), "{written}");
    }
    let set = with(
        "direction = \"other-way\"
axial_offset = -0.5
slope_from = 10.0
slope_to = 80.0
",
    );
    set.validate().unwrap();
    let written = toml::to_string(&set).unwrap();
    assert_eq!(toml::from_str::<Job>(&written).unwrap(), set);

    let spec = StrategySpec::named("project").unwrap();
    let uses = spec.uses();
    assert!(uses.boundary && !uses.stepover && !uses.ramp);
    assert_eq!(uses.curves, Some(Curves::Traced));
    let fresh = Operation::fresh("p", spec, (None, None, None));
    assert_eq!(fresh.boundary.kind, Boundary::Silhouette);
    assert_eq!(fresh.boundary.containment, Containment::Center);
    assert_eq!(fresh.linking.retraction, Retraction::Full);

    assert!(
        with(
            "axial_offset = inf
"
        )
        .validate()
        .is_err()
    );
    let mut picked = with("");
    picked.setups[0].operations[1].boundary.kind = Boundary::Selection;
    assert!(matches!(
        picked.validate(),
        Err(JobError::NotOffered {
            value: "selection",
            strategy: "project",
            ..
        })
    ));
}

/// A morph reads with its defaults, both ways on every slope, writes back only
/// what differs, starts on the part's silhouette with the tool's centre in it,
/// its stepover the cusp a parallel's is and staying down within 50 mm; and
/// refuses its picks as its boundary too, since they are its curves.
#[test]
fn morph_reads_and_writes_back() {
    let finish = "strategy = \"parallel\"
tool = \"finish-4-ball\"
angle = 90.0
";
    let with = |own: &str| -> Job {
        toml::from_str(&SAMPLE.replace(
            finish,
            &format!(
                "strategy = \"morph\"
tool = \"finish-4-ball\"
{own}"
            ),
        ))
        .unwrap()
    };
    let j = with("");
    j.validate().unwrap();
    assert_eq!(
        j.setups[0].operations[1].strategy,
        StrategySpec::Morph {
            direction: ProjectDirection::BothWays,
            slope_from: 0.0,
            slope_to: 90.0,
        }
    );
    let written = toml::to_string(&j).unwrap();
    for name in ["direction", "slope_from", "slope_to"] {
        assert!(!written.contains(name), "{written}");
    }
    let set = with(
        "direction = \"one-way\"
slope_from = 10.0
slope_to = 80.0
",
    );
    set.validate().unwrap();
    let written = toml::to_string(&set).unwrap();
    assert_eq!(toml::from_str::<Job>(&written).unwrap(), set);

    let spec = StrategySpec::named("morph").unwrap();
    assert_eq!(spec.name(), "morph");
    let uses = spec.uses();
    assert!(uses.boundary && uses.stepover && uses.stay_down && !uses.ramp);
    assert_eq!(uses.curves, Some(Curves::Traced));
    assert_eq!(uses.reach, Reach::Mm(50));
    assert_eq!(uses.links, Links::OverPart);
    let parallel = StrategySpec::named("parallel").unwrap();
    assert!(
        spec.default_expressions(StandIn::WOOD)
            .contains(&parallel.default_expressions(StandIn::WOOD)[0])
    );
    let fresh = Operation::fresh("m", spec, (None, None, None));
    assert_eq!(fresh.boundary.kind, Boundary::Silhouette);
    assert_eq!(fresh.boundary.containment, Containment::Center);

    let mut picked = with("");
    picked.setups[0].operations[1].boundary.kind = Boundary::Selection;
    assert!(matches!(
        picked.validate(),
        Err(JobError::NotOffered {
            value: "selection",
            strategy: "morph",
            ..
        })
    ));
}

/// A pencil reads with its defaults, both ways at a bitangency angle of
/// 20° with no overthickness and no stepovers, writes back only what differs,
/// and refuses an angle of none or a half turn, a negative overthickness, and
/// one with a cone, which grown all round is no longer a cone.
#[test]
fn pencil_reads_and_writes_back() {
    let finish = "strategy = \"parallel\"
tool = \"finish-4-ball\"
angle = 90.0
";
    let with = |own: &str| -> Job {
        let mut j: Job = toml::from_str(&SAMPLE.replace(
            finish,
            &format!(
                "strategy = \"pencil\"
tool = \"finish-4-ball\"
{own}"
            ),
        ))
        .unwrap();
        j.tools.insert("v".into(), vbit());
        j.tools.get_mut("v").unwrap().number = 5;
        j
    };
    let j = with("");
    j.validate().unwrap();
    assert_eq!(
        j.setups[0].operations[1].strategy,
        StrategySpec::Pencil {
            direction: CutDirection::BothWays,
            bitangency_angle: 20.0,
            overthickness: 0.0,
            stepovers: 0,
        }
    );
    let written = toml::to_string(&j).unwrap();
    for name in [
        "direction",
        "bitangency_angle",
        "overthickness",
        "stepovers",
    ] {
        assert!(!written.contains(name), "{written}");
    }
    let set = with(
        "direction = \"climb\"
bitangency_angle = 40.0
overthickness = 1.0
stepovers = 2
",
    );
    set.validate().unwrap();
    let written = toml::to_string(&set).unwrap();
    assert_eq!(toml::from_str::<Job>(&written).unwrap(), set);

    assert!(
        with(
            "bitangency_angle = 0.0
"
        )
        .validate()
        .is_err()
    );
    assert!(
        with(
            "bitangency_angle = 180.0
"
        )
        .validate()
        .is_err()
    );
    assert!(
        with(
            "overthickness = -0.5
"
        )
        .validate()
        .is_err()
    );
    let mut cone = with(
        "overthickness = 1.0
",
    );
    cone.setups[0].operations[1].tool = Some("v".into());
    assert!(matches!(cone.validate(), Err(JobError::WrongTool { .. })));
    let mut cone = with("");
    cone.setups[0].operations[1].tool = Some("v".into());
    cone.validate().unwrap();
}

/// Scallop reads with its defaults, climbing from the boundary in on every
/// slope (decision 0096), and writes back only what differs; its stepover is parallel's,
/// its passes kept in its field's order, each piece from its nearer end, and a
/// slope range that is no range is refused.
#[test]
fn scallop_reads_with_its_defaults() {
    let text = SAMPLE.replace(
        "strategy = \"parallel\"\ntool = \"finish-4-ball\"\nangle = 90.0\n",
        "strategy = \"scallop\"\ntool = \"finish-4-ball\"\n",
    );
    let mut j: Job = toml::from_str(&text).unwrap();
    j.validate().unwrap();
    let scallop = StrategySpec::Scallop {
        direction: CutDirection::Climb,
        order: PassOrder::OutsideIn,
        slope_from: 0.0,
        slope_to: 90.0,
    };
    assert_eq!(j.setups[0].operations[1].strategy, scallop);
    assert_eq!(StrategySpec::named("scallop"), Some(scallop));
    assert!(!scallop.cuts_both_ways() && scallop.one_way());
    let written = toml::to_string(&j).unwrap();
    assert!(written.contains("strategy = \"scallop\""), "{written}");
    for default in ["direction", "order", "slope_from", "slope_to"] {
        let key = format!(
            "
{default} ="
        );
        assert!(!written.contains(&key), "{default} written: {written}");
    }
    assert_eq!(toml::from_str::<Job>(&written).unwrap(), j);

    let op = &mut j.setups[0].operations[1];
    // In its field's order, each piece from its nearer end (decision 0035).
    assert!(!op.strategy.uses().reorder && op.strategy.uses().nearer_ends);
    let ball = j.tools["finish-4-ball"].clone();
    let parallel = Operation {
        strategy: StrategySpec::Parallel { angle: 0.0 },
        ..op.clone()
    };
    assert_eq!(
        default_stepover(op, &ball, 0.01),
        default_stepover(&parallel, &ball, 0.01)
    );

    op.strategy = StrategySpec::Scallop {
        direction: CutDirection::BothWays,
        order: PassOrder::InsideOut,
        slope_from: 10.0,
        slope_to: 60.0,
    };
    let written = toml::to_string(&j).unwrap();
    assert!(written.contains("direction = \"both-ways\""), "{written}");
    assert!(written.contains("order = \"inside-out\""), "{written}");
    assert_eq!(toml::from_str::<Job>(&written).unwrap(), j);

    for (from, to) in [(60.0, 10.0), (0.0, 95.0), (-5.0, 30.0)] {
        j.setups[0].operations[1].strategy = StrategySpec::Scallop {
            direction: CutDirection::BothWays,
            order: PassOrder::OutsideIn,
            slope_from: from,
            slope_to: to,
        };
        assert!(j.validate().is_err(), "{from}..{to} accepted");
    }
    let unknown = text.replace(
        "strategy = \"scallop\"\n",
        "strategy = \"scallop\"\nangle = 45.0\n",
    );
    assert!(toml::from_str::<Job>(&unknown).is_err());
}

/// Contour, flat, spiral, radial and morphed spiral finishing each read with
/// their defaults and write back only what differs from them; each refuses
/// another's settings.
#[test]
fn more_finishing_strategies_read_with_their_defaults() {
    let with = |strategy: &str, extra: &str, passes: &str| {
        SAMPLE.replace(
            "strategy = \"parallel\"\ntool = \"finish-4-ball\"\nangle = 90.0\npasses = { stepover = 0.4, feed = 2400.0 }\n",
            &format!("strategy = \"{strategy}\"\ntool = \"finish-4-ball\"\n{extra}passes = {{ {passes} }}\n"),
        )
    };
    let cases = [
        (
            with("contour", "", "stepdown = 0.5, feed = 2400.0"),
            StrategySpec::Contour {
                direction: CutDirection::Climb,
                order: ContourOrder::ByDepth,
                slope_from: 0.0,
                slope_to: 90.0,
            },
        ),
        (
            with("flat", "", "stepover = 1.5, feed = 2400.0"),
            StrategySpec::Flat {
                direction: CutDirection::Climb,
                order: PassOrder::OutsideIn,
            },
        ),
        (
            with("spiral", "", "stepover = 0.4, feed = 2400.0"),
            StrategySpec::Spiral {
                centre: None,
                inner_radius: 0.0,
                outer_radius: 0.0,
                direction: CutDirection::Climb,
                order: PassOrder::OutsideIn,
                slope_from: 0.0,
                slope_to: 90.0,
            },
        ),
        (
            with("radial", "", "stepover = 0.4, feed = 2400.0"),
            StrategySpec::Radial {
                centre: None,
                inner_radius: 0.0,
                outer_radius: 0.0,
                angle_from: 0.0,
                angle_to: 360.0,
                direction: RadialDirection::BothWays,
                slope_from: 0.0,
                slope_to: 90.0,
            },
        ),
        (
            with("morphed-spiral", "", "stepover = 0.4, feed = 2400.0"),
            StrategySpec::MorphedSpiral {
                centre: None,
                direction: CutDirection::Climb,
                order: PassOrder::OutsideIn,
                slope_from: 0.0,
                slope_to: 90.0,
            },
        ),
    ];
    for (text, spec) in cases {
        let j: Job = toml::from_str(&text).unwrap();
        j.validate().unwrap();
        assert_eq!(j.setups[0].operations[1].strategy, spec);
        let written = toml::to_string(&j).unwrap();
        assert!(
            written.contains(&format!("strategy = \"{}\"", spec.name())),
            "{written}"
        );
        for default in [
            "direction",
            "order",
            "slope_from",
            "slope_to",
            "centre",
            "inner_radius",
            "outer_radius",
            "angle_from",
            "angle_to",
        ] {
            assert!(
                !written.contains(&format!("\n{default} =")),
                "{default} written: {written}"
            );
        }
        assert_eq!(toml::from_str::<Job>(&written).unwrap(), j);
        // Scallop's angle is not theirs.
        let unknown = text.replace(
            &format!("strategy = \"{}\"\n", spec.name()),
            &format!("strategy = \"{}\"\nangle = 45.0\n", spec.name()),
        );
        assert!(toml::from_str::<Job>(&unknown).is_err(), "{}", spec.name());
    }
}

/// What each new finishing strategy uses of the settings every operation has,
/// and the stepover and stepdown it starts with.
#[test]
fn more_finishing_strategies_use_their_settings() {
    let j = sample();
    let ball = j.tools["finish-4-ball"].clone();
    let op = |strategy| Operation {
        strategy,
        ..j.setups[0].operations[1].clone()
    };
    let contour = op(StrategySpec::Contour {
        direction: CutDirection::Climb,
        order: ContourOrder::ByArea,
        slope_from: 30.0,
        slope_to: 90.0,
    });
    assert_eq!(contour.strategy.uses().depths, Depths::Required);
    assert!(!contour.strategy.uses().stepover);
    assert_eq!(contour.strategy.default_stepdown(), Some(1.0));
    assert_eq!(default_stepover(&contour, &ball, 0.01), None);
    let flat = op(StrategySpec::Flat {
        direction: CutDirection::Conventional,
        order: PassOrder::InsideOut,
    });
    assert!(flat.strategy.conventional());
    assert_eq!(flat.strategy.uses().depths, Depths::None);
    let over = default_stepover(&flat, &ball, 0.01).unwrap();
    assert!((over - 0.3 * ball.diameter).abs() < 1e-9, "{over}");
    let parallel = op(StrategySpec::Parallel { angle: 0.0 });
    for strategy in [
        StrategySpec::Spiral {
            centre: Some([1.0, 2.0]),
            inner_radius: 1.0,
            outer_radius: 10.0,
            direction: CutDirection::Climb,
            order: PassOrder::InsideOut,
            slope_from: 0.0,
            slope_to: 90.0,
        },
        StrategySpec::Radial {
            centre: None,
            inner_radius: 0.0,
            outer_radius: 0.0,
            angle_from: 0.0,
            angle_to: 180.0,
            direction: RadialDirection::Outward,
            slope_from: 0.0,
            slope_to: 90.0,
        },
        StrategySpec::MorphedSpiral {
            centre: None,
            direction: CutDirection::Climb,
            order: PassOrder::OutsideIn,
            slope_from: 0.0,
            slope_to: 45.0,
        },
    ] {
        let o = op(strategy);
        assert_eq!(
            default_stepover(&o, &ball, 0.01),
            default_stepover(&parallel, &ball, 0.01)
        );
        assert!(o.strategy.uses().reorder);
        assert!(o.strategy.slopes().is_some());
    }
}

/// A pattern about a centre is refused a radius or an angle it cannot have.
#[test]
fn patterns_about_a_centre_refuse_what_they_cannot_have() {
    let mut j = sample();
    let spiral = |inner: f64, outer: f64| StrategySpec::Spiral {
        centre: None,
        inner_radius: inner,
        outer_radius: outer,
        direction: CutDirection::Climb,
        order: PassOrder::OutsideIn,
        slope_from: 0.0,
        slope_to: 90.0,
    };
    for (inner, outer) in [(-1.0, 0.0), (5.0, 5.0), (6.0, 5.0), (0.0, f64::NAN)] {
        j.setups[0].operations[1].strategy = spiral(inner, outer);
        assert!(j.validate().is_err(), "{inner}..{outer} accepted");
    }
    j.setups[0].operations[1].strategy = spiral(2.0, 0.0);
    j.validate().unwrap();
    for (from, to) in [(90.0, 90.0), (0.0, 400.0), (10.0, 5.0)] {
        j.setups[0].operations[1].strategy = StrategySpec::Radial {
            centre: None,
            inner_radius: 0.0,
            outer_radius: 0.0,
            angle_from: from,
            angle_to: to,
            direction: RadialDirection::BothWays,
            slope_from: 0.0,
            slope_to: 90.0,
        };
        assert!(j.validate().is_err(), "{from}..{to} accepted");
    }
    j.setups[0].operations[1].strategy = StrategySpec::MorphedSpiral {
        centre: Some([f64::INFINITY, 0.0]),
        direction: CutDirection::Climb,
        order: PassOrder::OutsideIn,
        slope_from: 0.0,
        slope_to: 90.0,
    };
    assert!(j.validate().is_err());
}

/// Picks nothing reads are kept, and not checked: a boundary switched back to
/// the stock after picking, its model since taken out of the setup, still runs.
/// Read again, as a boundary or by a height, they are checked.
#[test]
fn picks_nothing_reads_do_not_stop_the_job() {
    let mut j = picked();
    let op = &mut j.setups[0].operations[1];
    op.selection.faces[0].model = "gone".into();
    op.selection.edges[0].at[0] = f64::NAN;
    j.validate().unwrap();
    j.setups[0].operations[1].heights.top = Some(Height {
        reference: HeightRef::Selection,
        offset: 0.0,
    });
    assert!(matches!(
        j.validate(),
        Err(JobError::PickedFromOtherModel { .. })
    ));
    j.setups[0].operations[1].heights.top = None;
    j.setups[0].operations[1].boundary.kind = Boundary::Selection;
    assert!(j.validate().is_err());
}

/// A value is refused naming the field at fault and what it must be.
#[test]
fn a_bad_value_names_its_field_and_range() {
    let mut j = sample();
    j.setups[0].operations[1].strategy = StrategySpec::Scallop {
        direction: CutDirection::BothWays,
        order: PassOrder::OutsideIn,
        slope_from: 30.0,
        slope_to: 20.0,
    };
    let err = j.validate().unwrap_err();
    assert!(
        matches!(&err, JobError::BadValue { field, value, .. } if field == "top/finish.slope_to" && *value == 20.0),
        "{err:?}"
    );
    assert!(err.to_string().contains("greater than slope_from"), "{err}");
    j.setups[0].operations[1].strategy = StrategySpec::Scallop {
        direction: CutDirection::BothWays,
        order: PassOrder::OutsideIn,
        slope_from: -1.0,
        slope_to: 20.0,
    };
    assert!(matches!(
        j.validate(),
        Err(JobError::BadValue { field, .. }) if field == "top/finish.slope_from"
    ));
    // Zero is a margin, not a mistake; below it is.
    let mut j = sample();
    let StockSpec::AroundModels { margin, .. } = &mut j.layouts[0].stocks[0].spec else {
        panic!("the sample's stock is around its models");
    };
    margin[0] = -1.0;
    let err = j.validate().unwrap_err();
    assert!(err.to_string().contains("at least zero"), "{err}");
    assert!(!err.to_string().contains("greater than zero"), "{err}");
}

/// Every value an operation's strategy reads is checked before anything runs,
/// and only those: a NaN margin on a 3D operation, a safe distance below the
/// material, a ramp that does not descend, a height that is not a number.
#[test]
fn every_value_a_strategy_reads_is_checked_up_front() {
    let field_of = |j: &Job| match j.validate() {
        Err(JobError::BadValue { field, .. }) => field,
        other => panic!("expected a bad value, got {other:?}"),
    };
    type Edit = fn(&mut Operation);
    let edits: [(&str, Edit); 6] = [
        ("top/rough.boundary.margin", |op| {
            op.boundary.margin = f64::NAN;
        }),
        ("top/rough.linking.safe_distance", |op| {
            op.linking.safe_distance = -1.0;
        }),
        ("top/rough.linking.ramp_angle", |op| {
            op.linking.ramp_angle = 0.0;
        }),
        ("top/rough.linking.ramp_feed", |op| {
            op.linking.ramp_feed = Some(0.0);
        }),
        ("top/rough.heights.clearance.offset", |op| {
            op.heights.clearance.offset = f64::INFINITY;
        }),
        ("top/rough.heights.bottom.offset", |op| {
            op.heights.bottom = Some(Height {
                reference: HeightRef::ModelBottom,
                offset: f64::NAN,
            });
        }),
    ];
    for (field, edit) in edits {
        let mut j = sample();
        edit(&mut j.setups[0].operations[0]);
        assert_eq!(field_of(&j), field);
    }
    let mut j = sample();
    j.setups[0].operations[1].linking.lead_radius = Some(-0.5);
    assert_eq!(field_of(&j), "top/finish.linking.lead_radius");

    // What a strategy does not read is not checked: a profile has no boundary,
    // and parallel finishing no ramp. Parallel is trimmed to a top, so that
    // is.
    let mut j = sample();
    j.setups[0].operations[1].linking.ramp_angle = f64::NAN;
    j.validate().unwrap();
    j.setups[0].operations[1].linking.ramp_angle = 2.0;
    j.setups[0].operations[1].heights.top = Some(Height {
        reference: HeightRef::StockTop,
        offset: f64::NAN,
    });
    assert_eq!(field_of(&j), "top/finish.heights.top.offset");
    j.setups[0].operations[1].heights.top = None;
    j.setups[0].operations[1].strategy = StrategySpec::Profile {
        side: ProfileSide::Outside,
        conventional: false,
    };
    j.setups[0].operations[1].boundary.margin = f64::NAN;
    j.setups[0].operations[1].linking.ramp_angle = 2.0;
    j.setups[0].operations[1].heights.top = None;
    j.setups[0].operations[1].tool = Some("rough-6-flat".into());
    j.validate().unwrap();
}

/// Settings a strategy has no use for are not required: a contour, a profile
/// and a drill have no stepover, and a drill no cutting feed.
#[test]
fn settings_a_strategy_does_not_use_are_not_required() {
    let mut j = sample();
    let finish = &mut j.setups[0].operations[1];
    finish.strategy = StrategySpec::named("contour").unwrap();
    finish.passes.stepdown = Some(1.0);
    finish.passes.stepover = 0.0;
    j.validate().unwrap();
    let finish = &mut j.setups[0].operations[1];
    finish.strategy = crate::testing::drilling(None);
    finish.tool = Some("rough-6-flat".into());
    finish.passes.feed = 0.0;
    j.validate().unwrap();
    j.setups[0].operations[1].strategy = StrategySpec::named("parallel").unwrap();
    assert!(matches!(
        j.validate(),
        Err(JobError::BadValue { field, .. }) if field == "top/finish.passes.stepover"
    ));
}

/// How each strategy links, and what a drill's picks and adaptive's stepover
/// are, is its `uses()`'s to say.
#[test]
fn each_strategy_says_how_it_links() {
    for name in ["parallel", "scallop", "spiral", "radial", "morphed-spiral"] {
        let s = StrategySpec::named(name).unwrap();
        assert_eq!(s.uses().links, Links::OverPart, "{name}");
    }
    // A contour's passes run round the part beside its walls, not over it: it
    // links as a level's do.
    for name in [
        "contour",
        "flat",
        "pocket-clearing",
        "pocket",
        "profile",
        "face",
    ] {
        assert_eq!(
            StrategySpec::named(name).unwrap().uses().links,
            Links::Level,
            "{name}"
        );
    }
    for name in ["adaptive", "drill"] {
        assert_eq!(
            StrategySpec::named(name).unwrap().uses().links,
            Links::Own,
            "{name}"
        );
    }
    let drill = StrategySpec::named("drill").unwrap().uses();
    assert!(drill.holes == Some(Holes::Rims) && !drill.feed && !drill.load);
    let adaptive = StrategySpec::named("adaptive").unwrap().uses();
    assert!(adaptive.load && adaptive.feed && adaptive.holes.is_none());
}

/// Each linking value left out is its strategy's own for the tool, as the run
/// cuts with it; given, it is as given.
#[test]
fn linking_values_default_as_the_strategy_says() {
    let op = |name: &str| Operation::new("o", StrategySpec::named(name).unwrap());
    // Each strategy's own longest link without lifting.
    assert_eq!(op("parallel").stay_down(6.0), 50.0);
    assert_eq!(op("scallop").stay_down(6.0), 12.0);
    assert_eq!(op("spiral").stay_down(6.0), 30.0);
    assert_eq!(op("contour").stay_down(6.0), 50.0);
    assert_eq!(op("flat").stay_down(6.0), 12.0);
    assert_eq!(op("pocket-clearing").stay_down(6.0), 30.0);
    assert_eq!(op("adaptive").stay_down(6.0), 30.0);
    assert_eq!(op("drill").stay_down(6.0), 0.0);
    assert!((op("contour").lead_radius(6.0) - 0.6).abs() < 1e-12);
    assert_eq!(op("pocket").lead_radius(6.0), 0.0);
    assert!((op("profile").helix_diameter(10.0, 0.0) - 9.0).abs() < 1e-12);
    // The 3D helix: 0.95 × the tool less its corners, no less than a
    // quarter of the tool; no smaller than half the tool less its corners.
    let clearing = op("pocket-clearing");
    assert!((clearing.helix_diameter(10.0, 0.0) - 9.5).abs() < 1e-12);
    assert!((clearing.helix_diameter(10.0, 1.0) - 7.6).abs() < 1e-12);
    assert!((clearing.helix_diameter(10.0, 5.0) - 2.5).abs() < 1e-12);
    assert!((clearing.least_helix_diameter(10.0, 0.0) - 5.0).abs() < 1e-12);
    assert!((clearing.least_helix_diameter(10.0, 5.0) - 2.5).abs() < 1e-12);
    // A new profile goes straight down; one whose entry is left out, as a job
    // file may, down a helix.
    assert_eq!(op("profile").entry(), Some(Entry::Plunge));
    let mut left_out = op("profile");
    left_out.linking.entry = None;
    assert_eq!(left_out.entry(), Some(Entry::Helix));
    assert_eq!(op("pocket").entry(), Some(Entry::Helix));
    assert_eq!(op("parallel").entry(), None);
    assert!(op("profile").leads(6.0).is_some());
    assert_eq!(op("pocket").leads(6.0), None);
    // The stepdown, or the tool without one, as a new pocket starts.
    let mut levels = op("pocket");
    levels.passes.stepdown = Some(2.0);
    assert_eq!(levels.ramp_stepdown(6.0), 2.0);
    assert_eq!(op("pocket").ramp_stepdown(6.0), 6.0);
    assert_eq!(op("parallel").ramp_stepdown(6.0), 6.0);
    let mut given = op("adaptive");
    given.linking.stay_down = Some(12.0);
    given.linking.entry = Some(Entry::Plunge);
    given.linking.ramp_stepdown = Some(0.5);
    assert_eq!(given.stay_down(6.0), 12.0);
    assert_eq!(given.entry(), Some(Entry::Plunge));
    assert_eq!(given.ramp_stepdown(6.0), 0.5);
}

/// The finishes laid over the part, as a pattern or as parallel's passes,
/// enter with no ramp, straight down onto the vertical lead, as pencil,
/// project and morph do; and are reordered the nearest next, where pencil,
/// project and morph keep their own order, and scallop its field's, each piece
/// from its nearer end (decision 0035).
#[test]
fn finishes_over_the_part_plunge_and_reorder() {
    for name in ["parallel", "scallop", "spiral", "radial", "morphed-spiral"] {
        let uses = StrategySpec::named(name).unwrap().uses();
        assert!(!uses.ramp && uses.lead_radius, "{name}");
        assert_eq!(uses.reorder, name != "scallop", "{name}");
        assert_eq!(uses.nearer_ends, name == "scallop", "{name}");
        assert!(uses.entries.is_empty(), "{name}");
    }
    for name in ["pencil", "project", "morph"] {
        let uses = StrategySpec::named(name).unwrap().uses();
        assert!(!uses.ramp && uses.lead_radius && !uses.reorder, "{name}");
    }
}

/// A job file written when these finishes ramped still reads, its ramp
/// settings left unread as any setting a strategy does not use is: even
/// ones that would be refused were they read.
#[test]
fn ramp_settings_on_a_finish_with_no_ramp_still_read() {
    for name in ["parallel", "scallop", "spiral", "radial", "morphed-spiral"] {
        let text = SAMPLE
            .replacen(
                "strategy = \"parallel\"\n",
                &format!(
                    "strategy = \"{name}\"\nlinking = {{ ramp_angle = 0.0, ramp_feed = -1.0, \
                     ramp_stepdown = -1.0 }}\n"
                ),
                1,
            )
            .replace("angle = 90.0\n", "");
        let j: Job = toml::from_str(&text).unwrap();
        j.validate().unwrap();
        let op = &j.setups[0].operations[1];
        assert_eq!(op.strategy.name(), name);
        assert_eq!(op.linking.ramp_angle, 0.0);
        assert_eq!(op.linking.ramp_feed, Some(-1.0));
        // And it writes them back as it read them.
        assert_eq!(
            toml::from_str::<Job>(&toml::to_string(&j).unwrap()).unwrap(),
            j
        );
    }
}

/// A pass is turned round to start at its nearer end where its operation
/// cuts both ways, as parallel's always do; asked to cut one way, only where
/// reversing is allowed.
#[test]
fn passes_are_turned_round_where_they_cut_both_ways() {
    let op = |strategy: StrategySpec| Operation::new("o", strategy);
    let named = |name: &str| StrategySpec::named(name).unwrap();
    assert!(op(named("parallel")).reverses());
    // A new one of each starts both ways.
    for name in ["spiral", "radial", "morphed-spiral"] {
        assert!(op(named(name)).reverses(), "{name}");
    }
    // A new scallop climbs, as one whose direction a file leaves out does
    // (decision 0096): its open passes are cut as laid.
    assert!(!op(named("scallop")).reverses());
    // As a job file that leaves the direction out reads them: a spiral climbs.
    for name in ["spiral", "morphed-spiral"] {
        let read = Operation {
            strategy: named(name),
            ..op(named(name))
        };
        assert!(!read.reverses(), "{name}");
        let mut allowed = read;
        allowed.linking.allow_reverse = true;
        assert!(allowed.reverses(), "{name}");
    }
    let one_way = op(StrategySpec::Radial {
        centre: None,
        inner_radius: 0.0,
        outer_radius: 0.0,
        angle_from: 0.0,
        angle_to: 360.0,
        direction: RadialDirection::Outward,
        slope_from: 0.0,
        slope_to: 90.0,
    });
    assert!(!one_way.reverses());
    let climbing = op(StrategySpec::Scallop {
        direction: CutDirection::Climb,
        order: PassOrder::OutsideIn,
        slope_from: 0.0,
        slope_to: 90.0,
    });
    assert!(!climbing.reverses());
    // Adaptive clearing's both ways is how it steers, not which end it takes.
    assert!(!named("adaptive").cuts_both_ways());
}

/// A new spiral and morphed spiral cut both ways, and say so in the job file;
/// one whose direction is left out, as a job file written before may, still
/// climbs.
#[test]
fn a_new_spiral_cuts_both_ways_and_says_so() {
    for name in ["spiral", "morphed-spiral"] {
        let fresh = StrategySpec::named(name).unwrap().fresh();
        assert_eq!(fresh.direction(), Some(CutDirection::BothWays), "{name}");
        let mut j = sample();
        j.setups[0].operations[1].strategy = fresh;
        let written = toml::to_string(&j).unwrap();
        assert!(written.contains("direction = \"both-ways\""), "{written}");
        assert_eq!(toml::from_str::<Job>(&written).unwrap(), j);
        let read = StrategySpec::named(name).unwrap();
        assert_eq!(read.direction(), Some(CutDirection::Climb), "{name}");
    }
    // Radial starts both ways already, as a file leaving it out; scallop
    // climbs, new or read (decision 0096).
    let radial = StrategySpec::named("radial").unwrap();
    assert_eq!(radial.fresh(), radial);
    assert!(radial.cuts_both_ways());
    let scallop = StrategySpec::named("scallop").unwrap();
    assert_eq!(scallop.fresh(), scallop);
    assert_eq!(scallop.direction(), Some(CutDirection::Climb));
}

/// A new flat finish goes straight down onto each ring; one whose entry a job
/// file leaves out ramps along its ring, as it always has. Its ramp is a
/// setting: ramp or plunge, and nothing else.
#[test]
fn a_new_flat_plunges_and_one_read_ramps() {
    let new = Operation::new("flat", StrategySpec::named("flat").unwrap());
    assert_eq!(new.linking.entry, Some(Entry::Plunge));
    assert_eq!(new.entry(), Some(Entry::Plunge));
    let mut read = new.clone();
    read.linking.entry = None;
    assert_eq!(read.entry(), Some(Entry::Ramp));
    assert_eq!(
        StrategySpec::named("flat").unwrap().uses().entries,
        [Entry::Ramp, Entry::Plunge]
    );
    let flat = |entry: &str| {
        let text = SAMPLE
            .replacen(
                "strategy = \"parallel\"\n",
                &format!("strategy = \"flat\"\nlinking = {{ entry = \"{entry}\" }}\n"),
                1,
            )
            .replace("angle = 90.0\n", "");
        toml::from_str::<Job>(&text).unwrap().validate()
    };
    flat("plunge").unwrap();
    flat("ramp").unwrap();
    assert!(matches!(
        flat("helix"),
        Err(JobError::NotOffered { field, .. }) if field.ends_with("linking.entry")
    ));
}

/// A new operation starts with its strategy's own depths and stock to leave,
/// and no tool.
#[test]
fn a_new_operation_starts_with_its_defaults() {
    let rough = Operation::new("rough", StrategySpec::named("adaptive").unwrap());
    assert_eq!(rough.name, "rough");
    assert_eq!(rough.tool, None);
    assert_eq!(rough.passes.stepdown, Some(2.0));
    assert_eq!(rough.passes.stock_to_leave.radial, 0.5);
    assert!(rough.enabled);
    let finish = Operation::new("finish", StrategySpec::named("parallel").unwrap());
    assert_eq!(finish.passes.stepdown, None);
    assert_eq!(finish.passes.stock_to_leave, StockToLeave::default());
    // Only a height from its picks, and not a drill's.
    assert!(!finish.can_measure_from_picks());
    let mut picked = picked();
    assert!(picked.setups[0].operations[1].can_measure_from_picks());
    picked.setups[0].operations[1].strategy = StrategySpec::named("drill").unwrap();
    assert!(!picked.setups[0].operations[1].can_measure_from_picks());
}

/// A fine stepdown is adaptive's, finer than its stepdown, and written back
/// only when given: one no finer than the stepdown would add no level, and is
/// refused rather than left to do nothing; a strategy without one ignores it.
#[test]
fn a_fine_stepdown_is_checked_and_kept() {
    let mut j = sample();
    let op = &mut j.setups[0].operations[0];
    op.strategy = StrategySpec::named("adaptive").unwrap();
    op.passes.fine_stepdown = Some(0.5);
    j.validate().unwrap();
    assert_eq!(j.setups[0].operations[0].fine_stepdown(), Some(0.5));
    let text = toml::to_string(&j).unwrap();
    assert!(text.contains("fine_stepdown = 0.5"), "{text}");
    assert_eq!(toml::from_str::<Job>(&text).unwrap(), j);

    for (fine, range) in [
        (2.0, "less than the stepdown"),
        (0.0, "finite and greater than zero"),
    ] {
        j.setups[0].operations[0].passes.fine_stepdown = Some(fine);
        match j.validate() {
            Err(JobError::BadValue {
                field, range: r, ..
            }) => {
                assert_eq!(field, "top/rough.passes.fine_stepdown");
                assert_eq!(r, range);
            }
            other => panic!("{fine}: {other:?}"),
        }
    }

    // Pocket clearing has none: given, it is not read.
    let op = &mut j.setups[0].operations[0];
    op.strategy = StrategySpec::named("pocket-clearing").unwrap();
    op.passes.fine_stepdown = Some(5.0);
    j.validate().unwrap();
    assert_eq!(j.setups[0].operations[0].fine_stepdown(), None);
}

/// The stepover `op`'s strategy starts with for `tool` at `tolerance`: its
/// default expression ([`StrategySpec::default_expressions`]), worked out.
fn default_stepover(op: &Operation, tool: &ToolSpec, tolerance: f64) -> Option<f64> {
    let (_, text) = op
        .strategy
        .default_expressions(StandIn::WOOD)
        .into_iter()
        .find(|(setting, _)| *setting == "passes.stepover")?;
    crate::job::expr::evaluate(&text, &|n| op.expression_value(n, Some(tool), tolerance)).ok()
}

/// A setup is cut on one of the job's machines, by name, as the docs write
/// it; a name the job has not, or a nose segment of no size, is refused
/// ([decision 0021]); and a shaft and holder setting reads as written.
///
/// [decision 0021]: ../../../../docs/decisions/0021-shank-and-holder.md
#[test]
fn a_setup_is_cut_on_a_machine_the_job_has() {
    let text = format!(
        "{SAMPLE}\n{}",
        r#"
[machines."80 mm ER20 spindle"]
spindle = "ER20"
nose = [
  { length = 19.5, diameter = 35.0 },
  { length = 6.5, diameter = 35.0 },
  { length = 15.0, lower_diameter = 70.0, upper_diameter = 78.0 },
]
"#
    );
    let mut j: Job = toml::from_str(&text).unwrap();
    j.outputs[0].machine = "80 mm ER20 spindle".into();
    j.setups[0].operations[0].passes.holder.mode = HolderMode::Trim;
    j.validate().unwrap();
    let m = j.machine(j.first_machine(0)).unwrap();
    assert_eq!(m.nose.len(), 3);
    assert!(!m.nose[2].is_cylinder());
    let back: Job = toml::from_str(&toml::to_string(&j).unwrap()).unwrap();
    assert_eq!(back, j);

    let mut unknown = j.clone();
    unknown.outputs[0].machine = "router".into();
    assert!(matches!(
        unknown.validate(),
        Err(JobError::UnknownMachine { .. })
    ));
    let mut bad = j;
    if let Some(m) = bad.machines.get_mut("80 mm ER20 spindle") {
        m.nose[1].lower_diameter = 0.0;
    }
    assert!(matches!(
        bad.validate(),
        Err(JobError::BadNose { segment: 2, .. })
    ));
}

/// A machine's motion reads as the docs write it, round trips, and a figure
/// no machine has is refused, saying which ([decision 0053]); a machine
/// without it has none, as before.
///
/// [decision 0053]: ../../../../docs/decisions/0053-how-a-machine-moves.md
#[test]
fn a_machine_says_how_it_moves() {
    let text = format!(
        "{SAMPLE}\n{}",
        r#"
[machines.router]
description = "a router"

[machines.router.motion]
top_speed = [15000.0, 15000.0, 7500.0]
acceleration = [600.0, 600.0, 400.0]
junction_deviation = 0.01
"#
    );
    let mut j: Job = toml::from_str(&text).unwrap();
    j.outputs[0].machine = "router".into();
    j.validate().unwrap();
    let motion = j.machine(j.first_machine(0)).unwrap().motion.unwrap();
    assert_eq!(motion.top_speed, [15000.0, 15000.0, 7500.0]);
    assert_eq!(motion.acceleration, [600.0, 600.0, 400.0]);
    assert_eq!(motion.junction_deviation, 0.01);
    let back: Job = toml::from_str(&toml::to_string(&j).unwrap()).unwrap();
    assert_eq!(back, j);

    let refused = |f: &dyn Fn(&mut Motion)| {
        let mut bad = j.clone();
        if let Some(m) = bad
            .machines
            .get_mut("router")
            .and_then(|m| m.motion.as_mut())
        {
            f(m);
        }
        bad.validate().unwrap_err().to_string()
    };
    assert_eq!(
        refused(&|m| m.top_speed[2] = 0.0),
        "machine 'router': its Z top speed must be above zero"
    );
    assert_eq!(
        refused(&|m| m.acceleration[0] = f64::NAN),
        "machine 'router': its X acceleration must be above zero"
    );
    assert_eq!(
        refused(&|m| m.junction_deviation = -0.1),
        "machine 'router': its junction deviation must not be below zero"
    );
    // Without it, nothing: a machine says only what it is given.
    let plain: Machine = toml::from_str("spindle = \"ER20\"").unwrap();
    assert_eq!(plain.motion, None);
    assert!(!toml::to_string(&plain).unwrap().contains("motion"));
}

/// A spindle's torque, worked by hand from its power and the speed from
/// which it has all of it, `P [kW] · 30 000 / (π n)` with `n` no lower than
/// that speed: a 2.5 kW spindle with all its power from 5 030 rev/min has
/// 75 000 / (π · 5 030) = 4.746 N·m at 500 and 75 000 / (π · 8 000) =
/// 2.984 N·m at 8 000, the gantry mill's published 4.7 and 3.0; a 2.2 kW
/// router spindle rated at 24 000 has 66 000 / (π · 24 000) = 0.875 N·m at
/// any speed below it. Its power below that speed falls with the speed.
#[test]
fn a_spindle_has_its_torque_from_its_nameplate() {
    let close = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 5e-4);
    let mill = Machine {
        power: Some(2.5),
        rated_rpm: Some(5030),
        max_rpm: Some(8000),
        ..Machine::default()
    };
    assert!(
        close(mill.torque_at(500.0), 4.746),
        "{:?}",
        mill.torque_at(500.0)
    );
    assert!(
        close(mill.torque_at(8000.0), 2.984),
        "{:?}",
        mill.torque_at(8000.0)
    );
    assert_eq!(format!("{:.1}", mill.torque_at(500.0).unwrap()), "4.7");
    assert_eq!(format!("{:.1}", mill.torque_at(8000.0).unwrap()), "3.0");
    assert!(close(mill.power_at(8000.0), 2.5));
    assert!(close(mill.power_at(5030.0), 2.5));
    assert!(close(mill.power_at(2515.0), 1.25));
    assert!(close(mill.power_at(0.0), 0.0));
    let router = Machine {
        power: Some(2.2),
        rated_rpm: Some(24000),
        ..Machine::default()
    };
    for rpm in [0.0, 6000.0, 12000.0, 24000.0] {
        assert!(close(router.torque_at(rpm), 0.875), "{rpm}");
    }
    // Rated nowhere, the fastest it turns is its rated speed, as a router's
    // nameplate gives it.
    let top_only = Machine {
        rated_rpm: None,
        max_rpm: Some(24000),
        ..router.clone()
    };
    assert_eq!(top_only.torque_at(6000.0), router.torque_at(6000.0));
    // Nothing said, nothing worked out.
    assert_eq!(Machine::default().torque_at(1000.0), None);
    let unrated = Machine {
        power: Some(2.2),
        ..Machine::default()
    };
    assert_eq!(unrated.power_at(1000.0), None);
}

/// A machine's spindle figures are each optional and written only when
/// given, read back as they were; a machine written before them reads as it
/// did; and a figure no spindle can have is refused, saying which.
#[test]
fn a_machine_says_what_its_spindle_does() {
    let text = format!(
        "{SAMPLE}\n{}",
        r#"
[machines.mill]
spindle = "ER20"
min_rpm = 0
max_rpm = 8000
power = 2.5
rated_rpm = 5030
reverses = false
coolant = ["flood"]
rough_conventional = true
"#
    );
    let mut j: Job = toml::from_str(&text).unwrap();
    j.outputs[0].machine = "mill".into();
    j.validate().unwrap();
    let mill = &j.machines["mill"];
    assert_eq!((mill.min_rpm, mill.max_rpm), (Some(0), Some(8000)));
    assert_eq!((mill.power, mill.rated_rpm), (Some(2.5), Some(5030)));
    assert_eq!(mill.reverses, Some(false));
    assert_eq!(mill.coolant, Some(vec![Coolant::Flood]));
    assert!(mill.rough_conventional);
    assert_eq!(mill.has_coolant(Coolant::Flood), Some(true));
    assert_eq!(mill.has_coolant(Coolant::Mist), Some(false));
    assert_eq!(mill.has_coolant(Coolant::Off), Some(true));
    assert!(!mill.says_only_its_post());
    let back: Job = toml::from_str(&toml::to_string(&j).unwrap()).unwrap();
    assert_eq!(back, j);
    // Each key written only when given: one alone writes only itself.
    let alone: Machine = toml::from_str("coolant = []").unwrap();
    assert_eq!(toml::to_string(&alone).unwrap(), "coolant = []\n");
    assert_eq!(alone.has_coolant(Coolant::Mist), Some(false));
    assert_eq!(Machine::default().has_coolant(Coolant::Mist), None);
    let plain: Machine = toml::from_str("spindle = \"ER20\"").unwrap();
    assert_eq!(toml::to_string(&plain).unwrap(), "spindle = \"ER20\"\n");
    assert_eq!(
        (plain.min_rpm, plain.max_rpm, plain.power, plain.rated_rpm),
        (None, None, None, None)
    );
    assert_eq!((plain.reverses, &plain.coolant), (None, &None));
    assert!(!plain.rough_conventional);

    let refused = |f: &dyn Fn(&mut Machine)| {
        let mut bad = j.clone();
        f(bad.machines.get_mut("mill").unwrap());
        bad.validate().unwrap_err().to_string()
    };
    assert_eq!(
        refused(&|m| m.max_rpm = Some(0)),
        "machine 'mill': its spindle's fastest speed must be above zero"
    );
    assert_eq!(
        refused(&|m| m.min_rpm = Some(9000)),
        "machine 'mill': its spindle's slowest speed must not be above its fastest"
    );
    assert_eq!(
        refused(&|m| m.power = Some(f64::NAN)),
        "machine 'mill': its spindle's power must be above zero"
    );
    assert_eq!(
        refused(&|m| m.rated_rpm = Some(0)),
        "machine 'mill': the speed its spindle has all its power from must be above zero"
    );
    assert_eq!(
        refused(&|m| m.rated_rpm = Some(9000)),
        "machine 'mill': the speed its spindle has all its power from must not be above \
         its fastest"
    );
}

/// A model is a file or a box. A box is read and written as `box`, with no
/// path; both at once, neither, a side of nothing and units on a box are
/// refused, each saying which model.
#[test]
fn a_model_is_a_file_or_a_box() {
    let file = "path = \"part.step\"";
    let boxed = |with: &str| SAMPLE.replace(file, with);
    let j: Job = toml::from_str(&boxed("box = [300.0, 150.0, 25.0]")).unwrap();
    j.validate().unwrap();
    assert_eq!(j.models[0].box_size, Some([300.0, 150.0, 25.0]));
    assert!(j.models[0].path.is_empty());
    let written = toml::to_string(&j.models[0]).unwrap();
    assert!(written.contains("box = [300.0, 150.0, 25.0]"), "{written}");
    assert!(!written.contains("path"), "{written}");
    // A file's model is written as it was: no `box`.
    let written = toml::to_string(&sample().models[0]).unwrap();
    assert!(!written.contains("box"), "{written}");

    for (model, says) in [
        (
            "path = \"part.step\"\nbox = [1.0, 1.0, 1.0]",
            "one or the other",
        ),
        ("", "give it a path, a box or a shape"),
        ("box = [300.0, 0.0, 25.0]", "model 'part'.box"),
        (
            "box = [300.0, 150.0, 25.0]\nunits = \"inch\"",
            "takes no units",
        ),
    ] {
        let j: Job = toml::from_str(&boxed(model)).unwrap();
        let e = j.validate().unwrap_err().to_string();
        assert!(e.contains(says), "{model:?}: {e}");
    }
}

/// A model may be a shape the job makes: read and written as `shape`, with
/// its kind and sizes, and no path. Each kind's sizes are its own; a size
/// of nothing, a tube's hole as wide as it, a cone wider at its top, a shape
/// with a file or a box, units and a body are refused, each saying which
/// model and what is wrong in words.
#[test]
fn a_model_may_be_a_shape() {
    let file = "path = \"part.step\"";
    let made = |with: &str| SAMPLE.replace(file, with);
    for (text, shape) in [
        (
            "shape = { kind = \"cylinder\", diameter = 40.0, height = 20.0 }",
            Shape::Cylinder {
                diameter: 40.0,
                height: 20.0,
            },
        ),
        (
            "shape = { kind = \"tube\", outer = 40.0, inner = 30.0, height = 20.0 }",
            Shape::Tube {
                outer: 40.0,
                inner: 30.0,
                height: 20.0,
            },
        ),
        (
            "shape = { kind = \"cone\", bottom = 40.0, top = 0.0, height = 30.0 }",
            Shape::Cone {
                bottom: 40.0,
                top: 0.0,
                height: 30.0,
            },
        ),
        (
            "shape = { kind = \"sphere\", diameter = 50.0 }",
            Shape::Sphere { diameter: 50.0 },
        ),
        (
            "shape = { kind = \"dome\", diameter = 50.0 }",
            Shape::Dome { diameter: 50.0 },
        ),
        (
            "shape = { kind = \"wedge\", length = 60.0, width = 30.0, height = 20.0 }",
            Shape::Wedge {
                length: 60.0,
                width: 30.0,
                height: 20.0,
            },
        ),
    ] {
        let j: Job = toml::from_str(&made(text)).unwrap();
        j.validate().unwrap();
        assert_eq!(j.models[0].shape, Some(shape));
        let written = toml::to_string(&j.models[0]).unwrap();
        assert!(
            written.contains(&format!("kind = \"{}\"", shape.kind())),
            "{written}"
        );
        assert!(
            !written.contains("path") && !written.contains("box"),
            "{written}"
        );
        let back: ModelDef = toml::from_str(&written).unwrap();
        assert_eq!(back.shape, Some(shape));
    }
    assert!(toml::from_str::<Job>(&made("shape = { kind = \"sphere\", height = 5.0 }")).is_err());

    for (model, says) in [
        (
            "shape = { kind = \"sphere\", diameter = 0.0 }",
            "model 'part' has a sphere diameter of 0, which must be more than nothing",
        ),
        (
            "shape = { kind = \"cone\", bottom = 40.0, top = -1.0, height = 30.0 }",
            "model 'part' has a cone top of -1, which must be nothing or more",
        ),
        (
            "shape = { kind = \"tube\", outer = 30.0, inner = 30.0, height = 20.0 }",
            "model 'part' is a tube whose inner diameter is not less than its outer diameter",
        ),
        (
            "shape = { kind = \"cone\", bottom = 10.0, top = 40.0, height = 30.0 }",
            "model 'part' is a cone wider at its top than at its foot",
        ),
        (
            "path = \"part.step\"\nshape = { kind = \"dome\", diameter = 50.0 }",
            "model 'part' has a file and is a dome too: it is one or the other",
        ),
        (
            "box = [1.0, 1.0, 1.0]\nshape = { kind = \"dome\", diameter = 50.0 }",
            "model 'part' is a box and a shape too: it is one or the other",
        ),
        (
            "shape = { kind = \"dome\", diameter = 50.0 }\nunits = \"inch\"",
            "model 'part' is a dome, which is in millimetres and takes no units",
        ),
        (
            "shape = { kind = \"dome\", diameter = 50.0 }\nbody = 1",
            "model 'part' is a dome, which has no bodies",
        ),
    ] {
        let j: Job = toml::from_str(&made(model)).unwrap();
        let e = j.validate().unwrap_err().to_string();
        assert!(e.contains(says), "{model:?}: {e}");
    }
}
