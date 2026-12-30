use std::path::Path;

use camcraft_engine::arrange::Arrangement;
use camcraft_job::orientation::{Axis, Orientation};
use camcraft_job::{
    Coating, Coolant, FixtureDef, Grade, Grain, GrainAxis, Holder, HolderSegment, LayoutPart,
    Material, MaterialKind, ModelDef, Motion, Preset, SpindleDirection, StockSpec, StrategySpec,
    TableTool, ToolMaterial,
};

use super::*;
use crate::parse_job;

/// The example job, with no model loaded: a pocket clearing (which clears
/// what the operations before it left), a parallel finish its machine can
/// change (its holder trimmed), and a second pocket clearing after them;
/// its rough tool with a preset; and a second setup, "under", the same, that
/// starts from fresh blocks.
pub(super) fn job() -> Job {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rail-jig.camcraft"),
    )
    .unwrap();
    let mut job = parse_job(&text, "rail-jig").unwrap();
    let mut again = job.setups[0].operations[0].clone();
    again.name = "again".into();
    job.setups[0].operations.push(again);
    let mut under = job.setups[0].clone();
    under.name = "under".into();
    job.setups.push(under);
    let preset: Preset = toml::from_str("name = \"Oak\"\nfeed = 1000.0\n").unwrap();
    job.tools.get_mut("rough-6-flat").unwrap().presets = vec![preset];
    job.validate().unwrap();
    job
}

/// The keys of setup `index` of `job` for the router, its models none of
/// them loaded, each setup it starts from keyed so too.
pub(super) fn keys_of(job: &Job, index: usize) -> SetupKeys {
    let models = Models::arranged(std::iter::empty(), Arrangement::none());
    let starts: Vec<SetupKeys> = job
        .starts(index)
        .unwrap_or_default()
        .into_iter()
        .map(|e| keys_of(job, e))
        .collect();
    let starts: Vec<&SetupKeys> = starts.iter().collect();
    let machine = job.machines[0].name.as_str();
    keys(job, index, Some(machine), &models, &starts).unwrap()
}

/// The names of the keys that differ between `a` and `b`, in a fixed order.
pub(super) fn moved(a: &SetupKeys, b: &SetupKeys) -> Vec<String> {
    let mut out = Vec::new();
    for (name, x, y) in [
        ("ground", a.ground, b.ground),
        ("ready", a.ready, b.ready),
        ("starts", a.starts, b.starts),
        ("grid", a.grid, b.grid),
    ] {
        if x != y {
            out.push(name.to_string());
        }
    }
    for (i, (x, y)) in a.ops.iter().zip(&b.ops).enumerate() {
        if x.op != y.op {
            out.push(format!("op{i}"));
        }
    }
    for (i, (x, y)) in a.ops.iter().zip(&b.ops).enumerate() {
        if x.passes != y.passes {
            out.push(format!("passes{i}"));
        }
    }
    if a.read != b.read {
        out.push("read".into());
    }
    out
}

/// The same of the keys [`moved`] leaves out: of each operation's stages, its
/// target, its own paths and its passes ready to link; then what the setup
/// starts from as its cuts meet it, what the part it meets is shaped by, and
/// what it leaves to a setup that starts from it.
pub(super) fn moved_beside(a: &SetupKeys, b: &SetupKeys) -> Vec<String> {
    let mut out = Vec::new();
    for i in 0..a.operations().min(b.operations()) {
        let (x, y) = (a.stages(i), b.stages(i));
        for (name, x, y) in [
            ("target", x.map(|s| s.target), y.map(|s| s.target)),
            ("paths", x.map(|s| s.paths), y.map(|s| s.paths)),
            ("planned", x.map(|s| s.passes), y.map(|s| s.passes)),
        ] {
            if x != y {
                out.push(format!("{name}{i}"));
            }
        }
    }
    for (name, x, y) in [
        ("from", a.from, b.from),
        ("world", a.world, b.world),
        ("left", a.left, b.left),
    ] {
        if x != y {
            out.push(name.to_string());
        }
    }
    out
}

/// What an edit of the job moves: the names of the keys [`moved`] tells, then
/// those [`moved_beside`] does.
pub(super) type Moves = (&'static [&'static str], &'static [&'static str]);
const NOTHING: Moves = (&[], &[]);
/// What shapes every cut.
pub(super) const EVERY_CUT: Moves = (
    &[
        "ground", "ready", "grid", "op0", "op1", "op2", "passes0", "passes1", "passes2", "read",
    ],
    &[
        "target0", "paths0", "planned0", "target1", "paths1", "planned1", "target2", "paths2",
        "planned2", "world", "left",
    ],
);
/// The rough tool, which the first and last operations use, both of which
/// clear what was left before them.
const ROUGH_TOOL: Moves = (
    &["op0", "op2", "passes0", "passes2", "read"],
    &[
        "target0", "paths0", "planned0", "target2", "paths2", "planned2", "left",
    ],
);
/// What of it only feeds read: their passes alone, and nothing that comes
/// after (decision 0130).
const ROUGH_TOOL_FED: Moves = (
    &["op0", "op2", "passes0", "passes2", "read"],
    &["planned0", "planned2"],
);
/// The finish tool, which the second operation uses: the last's passes too,
/// which clears after it.
const FINISH_TOOL: Moves = (
    &["op1", "passes1", "passes2", "read"],
    &[
        "target1", "paths1", "planned1", "paths2", "planned2", "left",
    ],
);
/// The machine, which the finish's holder is held on: its paths and passes,
/// those of the operation after it, and what is read.
const MACHINE: Moves = (
    &["op1", "op2", "passes1", "passes2", "read"],
    &["paths1", "planned1", "paths2", "planned2", "left"],
);
/// What of it only feeds read: the finish's passes alone, of the stages.
const MACHINE_FED: Moves = (&["op1", "op2", "passes1", "passes2", "read"], &["planned1"]);
/// What only the checks read.
pub(super) const READ: Moves = (&["read"], &[]);
/// What a stock is made of, which goes with what the setup leaves.
const STOCK_MATERIAL: Moves = (&["read"], &["left"]);

type Edit = fn(&mut Job);

/// For each field of a tool, a machine and a setup in turn, and what else of
/// the job a run is read from, an edit of it and the keys it moves, which are
/// those the app's own comparisons moved before the keys replaced them
/// ([decision 0086]).
///
/// [decision 0086]: ../../../../../docs/decisions/0086-a-run-is-kept-by-what-each-stage-is-made-from.md
fn table() -> Vec<(&'static str, Edit, Moves)> {
    fn rough(job: &mut Job) -> &mut ToolSpec {
        job.tools.get_mut("rough-6-flat").unwrap()
    }
    fn router(job: &mut Job) -> &mut Machine {
        job.spec_mut("router").unwrap()
    }
    vec![
        // ToolSpec, each field, on the rough tool.
        (
            "tool id",
            |j| rough(j).id = Some("system:x".into()),
            NOTHING,
        ),
        (
            "tool kind",
            |j| rough(j).kind = camcraft_job::ToolKind::Ball,
            ROUGH_TOOL,
        ),
        (
            "tool diameter",
            |j| rough(j).diameter = 5.0,
            (
                &["grid", "op0", "op2", "passes0", "passes2", "read"],
                &[
                    "target0", "paths0", "planned0", "target2", "paths2", "planned2", "left",
                ],
            ),
        ),
        ("tool corner", |j| rough(j).corner = 0.5, ROUGH_TOOL),
        ("tool angle", |j| rough(j).angle = Some(90.0), ROUGH_TOOL),
        (
            "tool tip diameter",
            |j| rough(j).tip_diameter = 1.0,
            ROUGH_TOOL,
        ),
        ("tool pitch", |j| rough(j).pitch = Some(1.0), ROUGH_TOOL),
        ("tool rpm", |j| rough(j).rpm = 12000, ROUGH_TOOL_FED),
        (
            "tool comment",
            |j| rough(j).comment = "other".into(),
            ROUGH_TOOL,
        ),
        ("tool flutes", |j| rough(j).flutes = Some(3), ROUGH_TOOL_FED),
        (
            "tool flute length",
            |j| rough(j).flute_length = Some(20.0),
            ROUGH_TOOL,
        ),
        (
            "tool shoulder length",
            |j| rough(j).shoulder_length = Some(22.0),
            ROUGH_TOOL,
        ),
        (
            "tool shank diameter",
            |j| rough(j).shank_diameter = Some(6.0),
            ROUGH_TOOL,
        ),
        (
            "tool overall length",
            |j| rough(j).overall_length = Some(50.0),
            ROUGH_TOOL,
        ),
        (
            "tool stickout",
            |j| rough(j).stickout = Some(30.0),
            ROUGH_TOOL,
        ),
        (
            "tool material",
            |j| rough(j).material = Some(ToolMaterial::Hss),
            ROUGH_TOOL,
        ),
        (
            "tool coating",
            |j| rough(j).coating = Some(Coating::Tin),
            NOTHING,
        ),
        (
            "tool centre cutting",
            |j| rough(j).centre_cutting = Some(false),
            ROUGH_TOOL,
        ),
        (
            "tool vendor",
            |j| rough(j).vendor = Some("v".into()),
            ROUGH_TOOL,
        ),
        (
            "tool product",
            |j| rough(j).product = Some("p".into()),
            ROUGH_TOOL,
        ),
        (
            "tool holder",
            |j| {
                rough(j).holder = Some(Holder {
                    name: "collet".into(),
                    segments: vec![HolderSegment {
                        length: 40.0,
                        lower_diameter: 30.0,
                        upper_diameter: 30.0,
                    }],
                });
            },
            ROUGH_TOOL,
        ),
        (
            "tool spindle",
            |j| rough(j).spindle = SpindleDirection::CounterClockwise,
            ROUGH_TOOL,
        ),
        (
            "tool coolant",
            |j| rough(j).coolant = Coolant::Flood,
            ROUGH_TOOL,
        ),
        ("tool presets", |j| rough(j).presets.clear(), ROUGH_TOOL_FED),
        // A preset's settings decide what an operation that takes it is
        // given; what it is for, and where it came from, nothing.
        (
            "preset feed",
            |j| rough(j).presets[0].feed = Some(900.0),
            ROUGH_TOOL_FED,
        ),
        (
            "preset material",
            |j| rough(j).presets[0].material = Some(MaterialKind::Steel),
            NOTHING,
        ),
        (
            "preset grade",
            |j| rough(j).presets[0].grade = Some(Grade::Mild),
            NOTHING,
        ),
        (
            "preset worked out",
            |j| rough(j).presets[0].worked_out = true,
            NOTHING,
        ),
        (
            "preset ramp angle",
            |j| rough(j).presets[0].ramp_angle = Some(2.0),
            NOTHING,
        ),
        // The other tool.
        (
            "finish tool diameter",
            |j| {
                j.tools.get_mut("finish-6-ball").unwrap().diameter = 8.0;
            },
            FINISH_TOOL,
        ),
        // A tool no operation of the setup names.
        (
            "a spare tool",
            |j| {
                j.tools.insert("spare".into(), ToolSpec::default());
            },
            NOTHING,
        ),
        // Machine, each field, on the router the NC program writes it on.
        (
            "machine id",
            |j| router(j).id = Some("system:x".into()),
            NOTHING,
        ),
        // The numbers tools have on it are posted, never cut or read:
        // nothing is made again for them.
        (
            "machine tool table",
            |j| {
                let held = TableTool::of("rough-6-flat", &j.tools["rough-6-flat"]);
                router(j).tool_table.insert(7, held);
            },
            NOTHING,
        ),
        (
            "machine given numbers",
            |j| {
                router(j).given_numbers.insert("rough-6-flat".into(), 7);
            },
            NOTHING,
        ),
        (
            "tool library name",
            |j| rough(j).library_name = Some("6 mm flat".into()),
            NOTHING,
        ),
        (
            "machine tool numbers",
            |j| {
                router(j).tool_numbers.insert("rough-6-flat".into(), 7);
            },
            NOTHING,
        ),
        (
            "machine description",
            |j| router(j).description = "other".into(),
            MACHINE_FED,
        ),
        (
            "machine post, built in",
            |j| router(j).post = "grbl".into(),
            READ,
        ),
        (
            "machine post, a file",
            |j| router(j).post = "mine.toml".into(),
            READ,
        ),
        (
            "machine spindle",
            |j| router(j).spindle = "er20".into(),
            MACHINE_FED,
        ),
        ("machine holders", |j| router(j).holders = true, MACHINE),
        (
            "machine nose",
            |j| {
                router(j).nose = vec![HolderSegment {
                    length: 30.0,
                    lower_diameter: 50.0,
                    upper_diameter: 50.0,
                }];
            },
            MACHINE,
        ),
        (
            "machine motion",
            |j| {
                router(j).motion = Some(Motion {
                    top_speed: [100.0; 3],
                    acceleration: [700.0; 3],
                    junction_deviation: 0.006,
                });
            },
            MACHINE,
        ),
        (
            "machine fastest feed",
            |j| router(j).fastest_feed = Some(5000.0),
            MACHINE_FED,
        ),
        (
            "machine min rpm",
            |j| router(j).min_rpm = Some(6000),
            MACHINE_FED,
        ),
        (
            "machine max rpm",
            |j| router(j).max_rpm = Some(24000),
            MACHINE_FED,
        ),
        (
            "machine power",
            |j| router(j).power = Some(2.2),
            MACHINE_FED,
        ),
        (
            "machine rated rpm",
            |j| router(j).rated_rpm = Some(18000),
            MACHINE_FED,
        ),
        (
            "machine reverses",
            |j| router(j).reverses = Some(true),
            MACHINE_FED,
        ),
        (
            "machine coolant",
            |j| router(j).coolant = Some(vec![Coolant::Mist]),
            MACHINE_FED,
        ),
        (
            "machine roughs conventional",
            |j| router(j).rough_conventional = true,
            MACHINE_FED,
        ),
        // Setup, each field, on the first setup.
        (
            "setup name",
            |j| j.setups[0].name = "side".into(),
            (
                &["ready", "read"],
                &[
                    "target0", "paths0", "planned0", "target1", "paths1", "planned1", "target2",
                    "paths2", "planned2", "world", "left",
                ],
            ),
        ),
        (
            "setup models",
            |j| {
                let mut other = j.models[0].clone();
                other.name = "other".into();
                j.models.push(other);
                j.layouts[0].parts.push(LayoutPart::of("other"));
                j.setups[0].models = vec![j.models[0].name.clone()];
            },
            EVERY_CUT,
        ),
        (
            "setup models, every part named",
            |j| {
                let all = j.layouts[0].models().map(str::to_string).collect();
                j.setups[0].models = all;
            },
            EVERY_CUT,
        ),
        (
            "setup's layout, another the same",
            |j| {
                let mut other = j.layouts[0].clone();
                other.name = "other".into();
                j.layouts.push(other);
                j.setups[0].places[0].layout = "other".into();
            },
            NOTHING,
        ),
        // Starts from: see `a_start_moves_what_reads_it`.
        (
            "setup orientation",
            |j| {
                j.setups[0].places[0].orientation = Orientation {
                    z: Axis::NegZ,
                    x: Axis::PosX,
                }
            },
            EVERY_CUT,
        ),
        (
            "setup origin",
            |j| {
                j.setups[0].origin = Origin::ModelOrigin {
                    offset: [0.0, 0.0, 1.0],
                }
            },
            EVERY_CUT,
        ),
        (
            "setup expressions",
            |j| {
                j.setups[0]
                    .expressions
                    .insert("origin.offset.2".into(), "1".into());
            },
            NOTHING,
        ),
        (
            "setup fixtures",
            |j| {
                let clamp: FixtureDef = toml::from_str(
                    "name = \"screw\"\nshape = \"cylinder\"\ndiameter = 6.0\n\
                     x = { from = \"max\", offset = -5.0 }\ny = { from = \"max\", offset = -5.0 }\n\
                     top = { ref = \"stock-top\", offset = 2.0 }\nclearance = 2.0\n",
                )
                .unwrap();
                j.setups[0].fixtures.push(clamp);
            },
            EVERY_CUT,
        ),
        (
            "setup operations, the finish's feed",
            |j| j.setups[0].operations[1].passes.feed += 1.0,
            (&["op1", "passes1", "passes2", "read"], &["planned1"]),
        ),
        (
            "setup operations, the first's stepover",
            |j| j.setups[0].operations[0].passes.stepover += 0.5,
            (
                &["op0", "passes0", "passes2", "read"],
                &[
                    "target0", "paths0", "planned0", "paths2", "planned2", "left",
                ],
            ),
        ),
        // The rest of what a run is read from.
        ("job tolerance", |j| j.tolerance = 0.02, EVERY_CUT),
        // What an operation's work warns of names lengths in it.
        (
            "job unit",
            |j| j.unit = camcraft_job::LengthUnit::Inch,
            EVERY_CUT,
        ),
        (
            "layout name",
            |j| {
                j.layouts[0].name = "renamed".into();
                j.setups[0].places[0].layout = "renamed".into();
            },
            NOTHING,
        ),
        (
            "stock name",
            |j| j.layouts[0].stocks[0].name = "renamed".into(),
            EVERY_CUT,
        ),
        (
            "stock shape",
            |j| {
                if let StockSpec::AroundModels { margin, .. } = &mut j.layouts[0].stocks[0].spec {
                    margin[2] = 5.0;
                }
            },
            EVERY_CUT,
        ),
        (
            "stock material",
            |j| j.layouts[0].stocks[0].material = Some(Material::of(MaterialKind::Softwood)),
            STOCK_MATERIAL,
        ),
        (
            "stock grain",
            |j| {
                j.layouts[0].stocks[0].material = Some(Material {
                    grain: Some(Grain::Along(GrainAxis::Y)),
                    ..Material::of(MaterialKind::Hardwood)
                });
            },
            STOCK_MATERIAL,
        ),
        (
            "NC program's work offset",
            |j| j.machines[0].programs[0].wcs = 55,
            NOTHING,
        ),
        // Where the keys differ from the comparisons before them, on
        // purpose: a model is keyed by what its file said when it was
        // loaded, not by where the file is, so a job saved in another folder
        // reads as it did with nothing written again (decision 0086). Moved
        // to another file, it is loaded from that one, and keyed by what
        // that one says.
        (
            "model file's path",
            |j| j.models[0].path = "elsewhere.step".into(),
            NOTHING,
        ),
        (
            "part placed",
            |j| j.layouts[0].parts[0].transform.position = [1.0, 0.0, 0.0],
            EVERY_CUT,
        ),
        (
            "part expressions",
            |j| {
                j.layouts[0].parts[0]
                    .expressions
                    .insert("transform.position.0".into(), "0".into());
            },
            NOTHING,
        ),
    ]
}

/// Each edit moves exactly the keys the table says, and the material after
/// each operation moves where it or one before it does.
#[test]
fn an_edit_moves_exactly_the_keys_it_should() {
    let before = keys_of(&job(), 0);
    assert_eq!(before, keys_of(&job(), 0), "made twice, the same");
    for (what, edit, expected) in table() {
        let mut j = job();
        edit(&mut j);
        let after = keys_of(&j, 0);
        assert_eq!(moved(&before, &after), expected.0, "{what}");
        assert_eq!(moved_beside(&before, &after), expected.1, "{what}, beside");
        let mut any = false;
        for i in 0..3 {
            any |= before.ops[i].op != after.ops[i].op;
            assert_eq!(before.after(i) != after.after(i), any, "{what}: after {i}");
        }
        // Asked without writing them out, operations cut alike where their
        // keys say they do.
        let base = job();
        for (a, b) in base.setups[0]
            .operations
            .iter()
            .zip(&j.setups[0].operations)
        {
            assert_eq!(
                cut_alike((&base, a), (&j, b)),
                operation(&base, a) == operation(&j, b),
                "{what}: {}",
                a.name
            );
        }
    }
}

/// A setup that comes to start from another moves what is laid out, the
/// material it starts from and so what is read, and every operation's
/// passes: it is laid out on what the other left, its heights and work zero
/// measured on the stock as it stands (decision 0108). No operation's own
/// paths move, though every one's material after it does: a run of it
/// stays drawn, out of date, until it is made again, keeping nothing.
#[test]
fn a_start_moves_what_reads_it() {
    let before = keys_of(&job(), 1);
    let mut j = job();
    j.setups[1].starts_from = Some("top".into());
    let after = keys_of(&j, 1);
    assert_eq!(
        moved(&before, &after),
        ["ready", "starts", "passes0", "passes1", "passes2", "read"]
    );
    assert!((0..3).all(|i| before.after(i) != after.after(i)));
    // The setup it starts from changed: the same, but for what is laid out.
    let mut changed = j.clone();
    changed.setups[0].operations[1].passes.feed += 1.0;
    assert_eq!(
        moved(&after, &keys_of(&changed, 1)),
        ["starts", "passes0", "passes1", "passes2", "read"]
    );
    // So with an adaptive clearing there.
    for job in [&mut j, &mut changed] {
        job.setups[1].operations[1].strategy = StrategySpec::named("adaptive").unwrap();
    }
    assert_eq!(
        moved(&keys_of(&j, 1), &keys_of(&changed, 1)),
        ["starts", "passes0", "passes1", "passes2", "read"]
    );
}

/// A grain finish's paths and passes follow the grain, and so do the paths
/// of each operation after it and the passes of one that clears after it.
#[test]
fn the_grain_moves_a_grain_finish() {
    let grained = || {
        let mut j = job();
        j.setups[0].operations[1].strategy =
            StrategySpec::named(camcraft_job::GRAIN_FINISH).unwrap();
        j.setups[0].operations[1].passes.holder.mode = camcraft_job::HolderMode::Off;
        j.layouts[0].stocks[0].material = Some(Material {
            grain: Some(Grain::Along(GrainAxis::X)),
            ..Material::of(MaterialKind::Hardwood)
        });
        j
    };
    let before = keys_of(&grained(), 0);
    let mut j = grained();
    if let Some(m) = j.layouts[0].stocks[0].material.as_mut() {
        m.grain = Some(Grain::Along(GrainAxis::Y));
    }
    assert_eq!(
        moved(&before, &keys_of(&j, 0)),
        ["op1", "op2", "passes1", "passes2", "read"]
    );
}

/// The keys are of what the run is given of its models: each loaded or not,
/// what its file said, and where its copies stand; not where its file is.
#[test]
fn a_model_is_keyed_by_what_it_said() {
    let j = job();
    let def: &ModelDef = &j.models[0];
    let loaded = |content: Option<&str>| {
        let body = camcraft_geom::topology::Body::derived(
            camcraft_geom::synthetic::plate_with_hole(20.0, 5.0, 4.0, 8),
        );
        crate::Model {
            bounds: body.mesh().bounds().unwrap(),
            file: std::sync::Arc::new(body.clone()),
            own: None,
            measured: Default::default(),
            body,
            path: def.path.clone(),
            content: content.map(str::to_string),
            units: "mm".into(),
            notes: Vec::new(),
            warnings: Vec::new(),
            bodies: Vec::new(),
        }
    };
    let with = |m: Option<&crate::Model>| {
        let models = Models::arranged(m.map(|m| (def.name.as_str(), m)), Arrangement::none());
        keys(&j, 0, Some("router"), &models, &[]).unwrap()
    };
    let (a, b, a_again) = (loaded(Some("aa")), loaded(Some("bb")), loaded(Some("aa")));
    assert_eq!(
        with(Some(&a)),
        with(Some(&a_again)),
        "the same file read twice"
    );
    assert_ne!(with(Some(&a)), with(Some(&b)), "the file changed");
    assert_ne!(with(Some(&a)), with(None), "not loaded");
}

/// What the stages of the operations of setup 0 of `job`, and of its second
/// setup, which starts from it, are kept under: each operation's target,
/// paths and passes in turn, then the second setup's.
fn staged(job: &Job) -> Vec<[Key; 3]> {
    (0..2)
        .flat_map(|setup| {
            let keys = keys_of(job, setup);
            (0..job.setups[setup].operations.len())
                .map(|i| {
                    let s = keys.stages(i).unwrap();
                    [s.target, s.paths, s.passes]
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A feed of an operation, and what of its tool only feeds read, reach its
/// own passes and no key of its paths; nor any stage of a later clearing of
/// what it left, or of a setup that starts from its (decision 0130). But
/// where its moves are fitted, or its feeds eased by the grain, so that a
/// feed may change what it leaves, both are reached; and the runs are read
/// again whichever.
#[test]
fn a_feed_reaches_what_comes_after_only_where_it_moves_a_cut() {
    let edits: [(&str, Edit); 5] = [
        ("feed", |j| j.setups[0].operations[1].passes.feed += 1.0),
        ("plunge feed", |j| {
            j.setups[0].operations[1].linking.plunge_feed += 1.0;
        }),
        ("spindle speed", |j| {
            j.setups[0].operations[1].passes.rpm = Some(1234);
        }),
        ("preset", |j| {
            j.setups[0].operations[1].preset = Some("Oak".into());
        }),
        ("flutes", |j| {
            j.tools.get_mut("finish-6-ball").unwrap().flutes = Some(7);
        }),
    ];
    let base = || {
        let mut j = job();
        j.setups[1].starts_from = Some("top".into());
        // Its own operations name other tools, so the tool's flutes are
        // changed for the first setup's alone.
        let other = j.tools["finish-6-ball"].clone();
        j.tools.insert("other-ball".into(), other);
        j.setups[1].operations[1].tool = Some("other-ball".into());
        j
    };
    let places: [(&str, bool, Edit); 3] = [
        ("neither", false, |_| {}),
        ("fitted", true, |j| {
            j.setups[0].operations[1].passes.smoothing = true;
        }),
        ("eased", true, |j| {
            j.setups[0].operations[1].passes.use_grain = true;
        }),
    ];
    for (how, places_it, set) in places {
        let mut was = base();
        set(&mut was);
        let before = staged(&was);
        for (what, edit) in edits {
            let mut now = was.clone();
            edit(&mut now);
            let after = staged(&now);
            let moved: Vec<[bool; 3]> = before
                .iter()
                .zip(&after)
                .map(|(a, b)| std::array::from_fn(|k| a[k] != b[k]))
                .collect();
            let (no, all) = ([false; 3], [true; 3]);
            // The clearing after it reads its material past its target.
            let rest = if places_it { [false, true, true] } else { no };
            let start = if places_it { all } else { no };
            assert_eq!(
                moved,
                [no, [false, false, true], rest, start, start, start],
                "{how}: {what}"
            );
            for setup in 0..2 {
                assert_ne!(
                    keys_of(&was, setup).read(),
                    keys_of(&now, setup).read(),
                    "{how}: {what}: setup {setup} is read again"
                );
            }
        }
    }
}
