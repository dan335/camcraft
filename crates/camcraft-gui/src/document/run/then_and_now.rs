//! The keys against the comparisons they replace: for each field of a tool,
//! a machine and a setup in turn, and what else a run is read from, what
//! `SetupInputs` said of an edit (`is_now`, `first_changed`, what stands,
//! where a run is cut back, the layout) and what `PassCache` kept passes by
//! (`stand_for`), the keys say too. Held here while both are, before the
//! comparisons are taken out (decision 0086).

use std::path::Path;

use camcraft_core::job::{
    Coating, Coolant, FixtureDef, Grade, Grain, GrainAxis, Holder, HolderSegment, Machine,
    Material, MaterialKind, Motion, Preset, SpindleDirection, ToolKind, ToolMaterial,
};
use camcraft_core::setup::frame::Axis;

use super::*;

/// The example job, none of its models loaded: a pocket clearing, a parallel
/// finish its machine can change (its holder trimmed), a second pocket
/// clearing after them; its rough tool with a preset; a second machine, the
/// mill, its NC program writing the setup too; and a second setup, "under",
/// the same, starting from the first.
fn doc() -> Document {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rail-jig.camcraft");
    let mut job = camcraft_session::read_job(&path).unwrap();
    let mut again = job.setups[0].operations[0].clone();
    again.name = "again".into();
    job.setups[0].operations.push(again);
    let mut under = job.setups[0].clone();
    under.name = "under".into();
    under.starts_from = Some("top".into());
    job.setups.push(under);
    let preset: Preset = toml::from_str("name = \"Oak\"\nfeed = 1000.0\n").unwrap();
    job.tools.get_mut("rough-6-flat").unwrap().presets = vec![preset];
    job.machines.insert(
        "mill".into(),
        Machine {
            post: "grbl".into(),
            ..Machine::default()
        },
    );
    let mut mill = job.outputs[0].clone();
    mill.name = "mill".into();
    mill.machine = "mill".into();
    mill.folder = Some("mill".into());
    job.outputs.push(mill);
    job.validate().unwrap();
    Document::opened(1, Some(path), job)
}

type Edit = fn(&mut Job);

#[allow(clippy::too_many_lines)]
fn edits() -> Vec<(&'static str, Edit)> {
    fn rough(job: &mut Job) -> &mut ToolSpec {
        job.tools.get_mut("rough-6-flat").unwrap()
    }
    fn router(job: &mut Job) -> &mut Machine {
        job.machines.get_mut("router").unwrap()
    }
    vec![
        ("nothing", |_| {}),
        ("tool id", |j| rough(j).id = Some("system:x".into())),
        ("tool kind", |j| rough(j).kind = ToolKind::Ball),
        ("tool diameter", |j| rough(j).diameter = 5.0),
        ("tool corner", |j| rough(j).corner = 0.5),
        ("tool angle", |j| rough(j).angle = Some(90.0)),
        ("tool tip diameter", |j| rough(j).tip_diameter = 1.0),
        ("tool pitch", |j| rough(j).pitch = Some(1.0)),
        ("tool number", |j| rough(j).number = 7),
        ("tool rpm", |j| rough(j).rpm = 12000),
        ("tool comment", |j| rough(j).comment = "other".into()),
        ("tool flutes", |j| rough(j).flutes = Some(3)),
        ("tool flute length", |j| rough(j).flute_length = Some(20.0)),
        ("tool shoulder length", |j| {
            rough(j).shoulder_length = Some(22.0)
        }),
        ("tool shank diameter", |j| {
            rough(j).shank_diameter = Some(6.0)
        }),
        ("tool overall length", |j| {
            rough(j).overall_length = Some(50.0)
        }),
        ("tool stickout", |j| rough(j).stickout = Some(30.0)),
        ("tool material", |j| {
            rough(j).material = Some(ToolMaterial::Hss)
        }),
        ("tool coating", |j| rough(j).coating = Some(Coating::Tin)),
        ("tool centre cutting", |j| {
            rough(j).centre_cutting = Some(false)
        }),
        ("tool vendor", |j| rough(j).vendor = Some("v".into())),
        ("tool product", |j| rough(j).product = Some("p".into())),
        ("tool holder", |j| {
            rough(j).holder = Some(Holder {
                name: "collet".into(),
                segments: vec![HolderSegment {
                    length: 40.0,
                    lower_diameter: 30.0,
                    upper_diameter: 30.0,
                }],
            });
        }),
        ("tool spindle", |j| {
            rough(j).spindle = SpindleDirection::CounterClockwise
        }),
        ("tool coolant", |j| rough(j).coolant = Coolant::Flood),
        ("tool presets", |j| rough(j).presets.clear()),
        ("preset feed", |j| rough(j).presets[0].feed = Some(900.0)),
        ("preset material", |j| {
            rough(j).presets[0].material = Some(MaterialKind::Steel)
        }),
        ("preset grade", |j| {
            rough(j).presets[0].grade = Some(Grade::Mild)
        }),
        ("preset worked out", |j| {
            rough(j).presets[0].worked_out = true
        }),
        ("preset ramp angle", |j| {
            rough(j).presets[0].ramp_angle = Some(2.0)
        }),
        ("finish tool diameter", |j| {
            j.tools.get_mut("finish-6-ball").unwrap().diameter = 8.0;
        }),
        ("finish tool gone", |j| {
            j.tools.remove("finish-6-ball");
        }),
        ("a spare tool", |j| {
            j.tools.insert("spare".into(), ToolSpec::default());
        }),
        ("machine id", |j| router(j).id = Some("system:x".into())),
        ("machine description", |j| {
            router(j).description = "other".into()
        }),
        ("machine post, built in", |j| router(j).post = "grbl".into()),
        ("machine post, a file", |j| {
            router(j).post = "mine.toml".into()
        }),
        ("machine spindle", |j| router(j).spindle = "er20".into()),
        ("machine holders", |j| router(j).holders = true),
        ("machine nose", |j| {
            router(j).nose = vec![HolderSegment {
                length: 30.0,
                lower_diameter: 50.0,
                upper_diameter: 50.0,
            }];
        }),
        ("machine motion", |j| {
            router(j).motion = Some(Motion {
                top_speed: [100.0; 3],
                acceleration: [700.0; 3],
                junction_deviation: 0.006,
            });
        }),
        ("machine fastest feed", |j| {
            router(j).fastest_feed = Some(5000.0)
        }),
        ("machine min rpm", |j| router(j).min_rpm = Some(6000)),
        ("machine max rpm", |j| router(j).max_rpm = Some(24000)),
        ("machine power", |j| router(j).power = Some(2.2)),
        ("machine rated rpm", |j| router(j).rated_rpm = Some(18000)),
        ("machine reverses", |j| router(j).reverses = Some(true)),
        ("machine coolant", |j| {
            router(j).coolant = Some(vec![Coolant::Mist])
        }),
        ("machine roughs conventional", |j| {
            router(j).rough_conventional = true
        }),
        ("the other machine", |j| {
            j.machines.get_mut("mill").unwrap().fastest_feed = Some(3000.0);
        }),
        ("setup name", |j| j.setups[0].name = "side".into()),
        ("setup models", |j| {
            let mut other = j.models[0].clone();
            other.name = "other".into();
            j.models.push(other);
            j.setups[0].models.push("other".into());
        }),
        ("setup stocks", |j| {
            let mut other = j.stocks[0].clone();
            other.name = "other".into();
            j.stocks.push(other);
            j.setups[0].stocks = vec!["other".into()];
        }),
        ("setup starts from", |j| j.setups[1].starts_from = None),
        ("setup orientation", |j| {
            j.setups[0].orientation = Orientation {
                z: Axis::NegZ,
                x: Axis::PosX,
            };
        }),
        ("setup origin", |j| {
            j.setups[0].origin = Origin::ModelOrigin {
                offset: [0.0, 0.0, 1.0],
            };
        }),
        ("setup expressions", |j| {
            j.setups[0]
                .expressions
                .insert("origin.offset.2".into(), "1".into());
        }),
        ("setup fixtures", |j| {
            let screw: FixtureDef = toml::from_str(
                "name = \"screw\"\nshape = \"cylinder\"\ndiameter = 6.0\n\
                 x = { from = \"max\", offset = -5.0 }\ny = { from = \"max\", offset = -5.0 }\n\
                 top = { ref = \"stock-top\", offset = 2.0 }\nclearance = 2.0\n",
            )
            .unwrap();
            j.setups[0].fixtures.push(screw);
        }),
        ("an operation's feed", |j| {
            j.setups[0].operations[1].passes.feed += 1.0;
        }),
        ("the first operation's stepover", |j| {
            j.setups[0].operations[0].passes.stepover += 0.5;
        }),
        ("the finish turned off", |j| {
            j.setups[0].operations[1].enabled = false
        }),
        ("the finish's holder off", |j| {
            j.setups[0].operations[1].passes.holder.mode = camcraft_core::job::HolderMode::Off;
        }),
        ("operations swapped", |j| j.setups[0].operations.swap(0, 1)),
        ("an operation added last", |j| {
            let copy = j.setups[0].operations[1].clone();
            j.setups[0].operations.push(copy);
        }),
        ("the last operation taken out", |j| {
            j.setups[0].operations.pop();
        }),
        ("job tolerance", |j| j.tolerance = 0.02),
        ("stock shape", |j| {
            if let StockSpec::AroundModels { margin, .. } = &mut j.stocks[0].spec {
                margin[2] = 5.0;
            }
        }),
        ("stock material", |j| {
            j.stocks[0].material = Some(Material::of(MaterialKind::Softwood));
        }),
        ("stock grain", |j| {
            j.stocks[0].material = Some(Material {
                grain: Some(Grain::Along(GrainAxis::Y)),
                ..Material::of(MaterialKind::Hardwood)
            });
        }),
        ("NC program's work offset", |j| {
            j.outputs[0].setups[0].wcs = 55
        }),
        ("model placed", |j| {
            j.models[0].transform.position = [1.0, 0.0, 0.0]
        }),
        // Not held here, as the keys differ on purpose: a model's file moved
        // to another path, which the keys take by what it said when it was
        // loaded; and a machine's profile file changed for another, which the
        // checks do not read (decision 0086).
    ]
}

/// What `PassCache` kept operation `k` of `kept`'s passes by, asked for
/// operation `i` of `now`, as it was before the keys.
fn stood_for(kept: &SetupInputs, k: usize, now: &SetupInputs, i: usize) -> bool {
    let Some((op, tool)) = now.operation(i) else {
        return false;
    };
    let after_the_same = || {
        k == i && (0..i).all(|j| kept.operation(j) == now.operation(j)) && kept.starts_alike(now)
    };
    kept.operation(k) == Some((op, tool))
        && kept.cuts_alike(now)
        && kept.passes_alike_on_machines(now, i)
        && kept.passes_alike_on_grain(now, i)
        && (!op.strategy.uses().rest || after_the_same())
}

/// For setup `index`, run for machine `ran_for` and asked of now for machine
/// `asked_for`: where an edit says otherwise through the keys than it did
/// through the comparisons, said in `out`.
fn agree(index: usize, ran_for: Option<&str>, asked_for: Option<&str>, out: &mut Vec<String>) {
    let mut differ = |what: &str, old: String, new: String| {
        if old != new {
            out.push(format!("{what}: {old} against {new}"));
        }
    };
    for (what, edit) in edits() {
        let mut d = doc();
        let then = SetupInputs::of_for(&d.job, &d, index, ran_for).unwrap();
        let kept = d.keys_now(index, ran_for).unwrap();
        edit(&mut d.job);
        let what = format!("{what}, setup {index}, {ran_for:?} asked for {asked_for:?}");
        let now_inputs = SetupInputs::of_for(&d.job, &d, index, asked_for).unwrap();
        let now = d.keys_now(index, asked_for).unwrap();
        let then_now = d.keys_now(index, ran_for).unwrap();
        let against = now.against(&kept).starting_as(&then_now);
        let setup = d.job.setups[index].clone();
        let n = then.operations();
        // Each operation was compared alone; its key holds whether the
        // machine and the grain reach it, which an operation before it
        // decides too. So where one before it changed, the keys may say it
        // does not stand where the comparison said it did, though nothing
        // after a changed operation is kept: what stands from the first is
        // the same, and the keys never keep one the comparison would not.
        let (old, new) = (
            d.unchanged_from(&then, index, asked_for),
            against.standing(),
        );
        let leading = |v: &[bool]| v.iter().take_while(|s| **s).count();
        let never_more = old.iter().zip(&new).all(|(o, n)| *o || !*n);
        differ(
            &format!("{what}: standing {old:?} {new:?}"),
            format!("{} {}", leading(&old), true),
            format!("{} {}", leading(&new), never_more),
        );
        // A setup started from compared whole, expressions too, where a
        // clearing of what was left asked for its passes; read alike
        // everywhere else. An expression decides nothing but through the
        // value it writes, which is compared: the keys read the start as the
        // rest of the comparisons did (decision 0086).
        let the_start_whole = index == 1 && what.starts_with("setup expressions");
        for k in (0..n).filter(|_| !the_start_whole) {
            for i in 0..setup.operations.len() {
                differ(
                    &format!("{what}: passes {k} for {i}"),
                    stood_for(&then, k, &now_inputs, i).to_string(),
                    (kept.passes(k) == now.passes(i)).to_string(),
                );
            }
        }
        if ran_for != asked_for {
            continue;
        }
        let against = now.against(&kept);
        differ(
            &format!("{what}: read"),
            then.is_now(&d, index).to_string(),
            against.read_stands().to_string(),
        );
        differ(
            &format!("{what}: first changed"),
            format!("{:?}", then.first_changed(&d, index)),
            format!("{:?}", against.first_changed()),
        );
        let cut = then.cut_is_now(&d, index);
        differ(
            &format!("{what}: cut back"),
            format!(
                "{:?}",
                (0..n).find(|&i| !(cut && then.op_is_now(&d.job, &setup, i, ran_for)))
            ),
            format!("{:?}", against.first_gone(n)),
        );
        differ(
            &format!("{what}: layout"),
            then.layout_is_now(&d, index).to_string(),
            (now.layout() == kept.layout()).to_string(),
        );
        differ(
            &format!("{what}: layout alone"),
            then.layout_is_now(&d, index).to_string(),
            (d.layout_key(index) == Some(kept.layout())).to_string(),
        );
    }
}

#[test]
fn the_keys_say_what_the_comparisons_said() {
    let mut out = Vec::new();
    agree(0, Some("router"), Some("router"), &mut out);
    agree(1, Some("router"), Some("router"), &mut out);
    agree(0, Some("router"), Some("mill"), &mut out);
    agree(0, Some("mill"), Some("router"), &mut out);
    agree(1, Some("mill"), Some("router"), &mut out);
    assert!(
        out.is_empty(),
        "{}",
        out.join(
            "
"
        )
    );
}
