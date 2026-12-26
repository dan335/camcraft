//! Replacing a tool of the job: which operations change, what becomes of
//! their speeds and feeds, the number the new tool gets, and that one undo
//! takes all of it back.

use std::path::Path;

use camcraft_core::job::{
    Machine, NumberFrom, Operation, Preset, StrategySpec, TableTool, ToolKind, ToolSpec,
};

use super::*;

const OLD: &str = "rough-6-flat";

/// The example's job, its finish cutting with the rough's tool too, so two
/// operations use it, on one machine that uses tool numbers.
fn example() -> Document {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut job = camcraft_session::read_job(&dir.join("rail-jig.camcraft")).unwrap();
    job.setups[0].operations[1].tool = Some(OLD.into());
    job.setups[0].operations[1].preset = None;
    let mut doc = Document::opened(1, Some(dir.join("rail-jig.camcraft")), job);
    doc.checkpoint();
    doc
}

/// A flat end mill of the tool library, `diameter` across, with `presets`.
fn flat(id: &str, diameter: f64, presets: Vec<Preset>) -> ToolSpec {
    ToolSpec {
        id: Some(id.into()),
        diameter,
        presets,
        ..ToolSpec::default()
    }
}

fn library(name: &str, spec: ToolSpec) -> NewTool {
    NewTool::OfLibrary(name.into(), Box::new(spec))
}

fn both() -> Vec<At> {
    vec![("top".into(), 0), ("top".into(), 1)]
}

fn machine(doc: &mut Document) -> &mut Machine {
    let name = doc.job.outputs[0].machine.clone();
    doc.job.machines.get_mut(&name).unwrap()
}

fn number(doc: &Document, tool: &str) -> (u32, NumberFrom) {
    let machine = doc.job.outputs[0].machine.clone();
    let n = doc.job.tool_number_on(Some(&machine), tool).unwrap();
    (n.number, n.from)
}

/// The job is its programs' to post: no two cutters under one number, as the
/// job's check refuses.
fn sound(doc: &Document) {
    doc.job.check_tool_numbers().unwrap();
}

/// Every operation replaced: the new tool takes the old one's number, typed
/// for the job, on each machine; the old tool, used by nothing, stays until
/// the job is saved; and one undo puts back the tools, the numbers and the
/// feeds, with no step left over.
#[test]
fn a_tool_is_replaced_everywhere_in_one_edit() {
    let mut doc = example();
    doc.job
        .machines
        .insert("second".into(), Machine::posting("masso"));
    doc.type_tool_number("masso", OLD, Some(4));
    doc.checkpoint();
    let was = doc.job.clone();
    let steps = doc.undo_name();
    let feeds = Preset {
        name: "any".into(),
        ..Preset::default()
    };
    let new = library("flat-8", flat("a", 8.0, vec![feeds]));
    assert_eq!(doc.replace_tool(OLD, &new, &both()).unwrap(), "flat-8");
    let ops = &doc.job.setups[0].operations;
    assert!(ops.iter().all(|o| o.tool.as_deref() == Some("flat-8")));
    assert_eq!(number(&doc, "flat-8"), (4, NumberFrom::Typed));
    let second = doc.job.tool_number_on(Some("second"), "flat-8").unwrap();
    let there = was.tool_number_on(Some("second"), OLD).unwrap();
    assert_eq!(
        (second.number, second.from),
        (there.number, NumberFrom::Typed)
    );
    assert!(doc.job.tools.contains_key(OLD), "until it is saved");
    sound(&doc);

    let after = doc.job.clone();
    doc.checkpoint();
    assert_eq!(doc.job, after, "finished as it was made");
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("replace tool rough-6-flat with flat-8")
    );
    doc.undo();
    assert_eq!(doc.job, was, "the tools, the numbers and the feeds");
    assert_eq!(doc.undo_name(), steps, "one step");
    doc.redo();
    assert_eq!(doc.job, after);
}

/// Only some operations replaced: the old tool keeps its number and the new
/// one gets a number of its own.
#[test]
fn a_tool_replaced_in_part_keeps_its_number() {
    let mut doc = example();
    doc.type_tool_number("masso", OLD, Some(4));
    let new = library("flat-8", flat("a", 8.0, vec![]));
    let shown = doc.replacing(OLD, &new, &both()[..1]).unwrap().numbers;
    doc.replace_tool(OLD, &new, &both()[..1]).unwrap();
    assert_eq!(number(&doc, OLD), (4, NumberFrom::Typed));
    assert_eq!(number(&doc, "flat-8"), (5, NumberFrom::Given));
    sound(&doc);
    assert_eq!(shown[0].number.number, 5, "as the dialog said");
    assert!(!shown[0].taken);
}

/// A tool the machine has loaded has the machine's number, whatever the old
/// one had. The old one, still used and typed that number, gives it up, and
/// the dialog says what it is then.
#[test]
fn a_loaded_tool_keeps_the_machines_number() {
    for (from, typed) in [("typed", true), ("given", false)] {
        let mut doc = example();
        let spec = flat("a", 8.0, vec![]);
        let had = number(&doc, OLD).0;
        let at = if typed { 3 } else { had };
        if typed {
            doc.type_tool_number("masso", OLD, Some(at));
        }
        let new = library("flat-8", spec.clone());
        let held = TableTool::of("flat-8", &spec);
        machine(&mut doc).tool_table.insert(at, held);
        doc.job.keep_tool_numbers();
        doc.checkpoint();
        let table = machine(&mut doc).tool_table.clone();
        let mut whole = Document::opened(2, None, doc.job.clone());
        whole.replace_tool(OLD, &new, &both()).unwrap();
        assert_eq!(number(&whole, "flat-8"), (at, NumberFrom::Table), "{from}");
        sound(&whole);

        let shown = doc.replacing(OLD, &new, &both()[..1]).unwrap().numbers;
        doc.replace_tool(OLD, &new, &both()[..1]).unwrap();
        assert_eq!(number(&doc, "flat-8"), (at, NumberFrom::Table), "{from}");
        assert_ne!(number(&doc, OLD).0, at, "{from}");
        sound(&doc);
        if typed {
            assert_eq!(shown[0].old_moves_to, Some(number(&doc, OLD).0));
        }
        assert_eq!(machine(&mut doc).tool_table, table, "never changed");
    }
}

/// The number is not taken where a copy of the old cutter is still written
/// under it, nor does a tool the job already uses lose its own.
#[test]
fn a_number_still_in_use_is_not_taken() {
    let mut doc = example();
    // A copy of the old tool, one cutter with it, cutting the second.
    let copy = ToolSpec {
        library_name: Some(OLD.into()),
        ..doc.job.tools[OLD].clone()
    };
    doc.job.tools.insert("copy".into(), copy);
    doc.job.setups[0].operations[1].tool = Some("copy".into());
    doc.checkpoint();
    let shared = number(&doc, OLD).0;
    assert_eq!(number(&doc, "copy").0, shared);
    let new = library("flat-8", flat("a", 8.0, vec![]));
    doc.replace_tool(OLD, &new, &both()[..1]).unwrap();
    assert_eq!(number(&doc, "copy").0, shared);
    assert_ne!(number(&doc, "flat-8").0, shared);
    sound(&doc);

    // A tool the job uses already keeps the number it has.
    let mut doc = example();
    let ball = doc.job.setups[0].operations[1].clone();
    let mut other = ball.clone();
    other.name = "other".into();
    other.tool = Some("finish-6-ball".into());
    doc.job.setups[0].operations.push(other);
    doc.checkpoint();
    let had = number(&doc, "finish-6-ball");
    let new = NewTool::OfJob("finish-6-ball".into());
    doc.replace_tool(OLD, &new, &both()).unwrap();
    assert_eq!(number(&doc, "finish-6-ball"), had);
    sound(&doc);
}

/// The new tool's preset for the stock is copied in, and one that is for no
/// material, or another, is not: the operation then keeps its speeds and
/// feeds, the speed the old tool itself said among them. What was set by hand
/// is kept either way, formulas too, and is listed.
#[test]
fn speeds_and_feeds_follow_the_stock_and_what_was_set_by_hand_stays() {
    let mut doc = example();
    let material = camcraft_core::job::Material::of(camcraft_core::job::MaterialKind::Hardwood);
    doc.job.layouts[0].stocks[0].material = Some(material);
    let preset = Preset {
        name: "hardwood".into(),
        material: Some(camcraft_core::job::MaterialKind::Hardwood),
        rpm: Some(17_000),
        feed: Some(3210.0),
        plunge_feed: Some(456.0),
        ..Preset::default()
    };
    // As new, but for a plunge feed typed and a feed worked out by hand.
    let mut fresh = doc.operation_defaults("top", 0).unwrap();
    fresh.linking.plunge_feed = 111.0;
    fresh.expressions.remove("linking.plunge_feed");
    // Left out, which is nothing typed.
    fresh.linking.ramp_feed = None;
    fresh.expressions.remove("linking.ramp_feed");
    doc.job.setups[0].operations[0] = fresh;
    let mut second = doc.operation_defaults("top", 1).unwrap();
    second
        .expressions
        .insert("passes.feed".into(), "50 * 20".into());
    doc.job.setups[0].operations[1] = second;
    doc.checkpoint();
    doc.work_out_expressions();
    let was = doc.job.setups[0].operations.clone();

    let new = library("flat-8", flat("a", 8.0, vec![preset.clone()]));
    let shown = doc.replacing(OLD, &new, &both()).unwrap().operations;
    assert_eq!(shown[0].speeds, Speeds::Preset("hardwood".into()));
    assert_eq!(shown[0].kept, ["linking.plunge_feed"]);
    assert_eq!(shown[1].kept, ["passes.feed"]);
    let mut with = Document::opened(2, None, doc.job.clone());
    with.replace_tool(OLD, &new, &both()).unwrap();
    let ops = &with.job.setups[0].operations;
    assert_eq!(ops[0].preset.as_deref(), Some("hardwood"));
    assert_eq!(ops[0].passes.rpm, Some(17_000));
    assert_eq!(ops[0].passes.feed, 3210.0);
    assert_eq!(ops[0].linking.plunge_feed, 111.0, "typed");
    assert_eq!(ops[1].linking.plunge_feed, 456.0, "not typed in this one");
    assert_eq!(ops[1].passes.feed, 1000.0);
    assert_eq!(ops[1].expressions["passes.feed"], "50 * 20", "its formula");
    assert_eq!(
        *ops,
        [shown[0].operation.clone(), shown[1].operation.clone()]
    );

    // Not for this stock.
    for material in [None, Some(camcraft_core::job::MaterialKind::HardPlastic)] {
        let other = Preset {
            material,
            ..preset.clone()
        };
        let mut spec = flat("a", 8.0, vec![other]);
        spec.rpm = 9000;
        let new = library("flat-8", spec);
        let mut kept = Document::opened(3, None, doc.job.clone());
        let shown = kept.replacing(OLD, &new, &both()).unwrap().operations;
        assert_eq!(shown[0].speeds, Speeds::Kept, "{material:?}");
        kept.replace_tool(OLD, &new, &both()).unwrap();
        let op = &kept.job.setups[0].operations[0];
        assert_eq!(op.preset, None);
        assert_eq!(op.passes.feed, was[0].passes.feed);
        let turned = was[0].passes.rpm.unwrap_or(doc.job.tools[OLD].rpm);
        assert_eq!(op.passes.rpm, Some(turned), "as it turned");
    }
}

/// Every setting a preset changes in an operation, of any strategy, is one of
/// those looked at for what the person set.
#[test]
fn every_setting_a_preset_sets_is_looked_at() {
    let version = camcraft_core::job::JOB_VERSION;
    let list = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../camcraft-core/job-defaults/version-{version}.txt"
    ));
    let text = std::fs::read_to_string(list).unwrap();
    let names = (text.lines()).find_map(|l| l.strip_prefix("- strategy: "));
    for name in names.unwrap().split(", ") {
        let op = Operation::new("op", StrategySpec::named(name).unwrap());
        let with = |v: f64| {
            let mut op = op.clone();
            // Multiple depths on: a preset's stepdown is taken only then.
            op.passes.stepdown = Some(9.0);
            super::replace::given_every(&op, v)
        };
        let (a, b) = (with(1.5), with(2.5));
        let known: Vec<&str> = cut_settings(&a).iter().map(|(p, _)| *p).collect();
        let (a, b) = (super::history::leaves_of(&a), super::history::leaves_of(&b));
        assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
        for (path, value) in &a {
            let place = path.strip_prefix("expressions.").unwrap_or(path);
            assert!(
                b[path] == *value || known.contains(&place),
                "{name}: {path}"
            );
        }
    }
}

/// An operation the new tool cannot cut is said, as the job's own check
/// refuses it, with the new speeds and feeds; the others are not.
#[test]
fn an_operation_the_new_tool_cannot_cut_is_said() {
    let mut doc = example();
    doc.job.setups[0].operations[0].strategy = StrategySpec::named("face").unwrap();
    let mut spec = flat("a", 8.0, vec![]);
    spec.kind = ToolKind::Ball;
    let new = library("ball-8", spec.clone());
    let shown = doc.replacing(OLD, &new, &[]).unwrap().operations;
    let refused = shown[0].operation.cannot_use(&spec).unwrap();
    assert_eq!(shown[0].cannot.as_deref(), Some(refused));
    assert!(!shown[0].fixed);
    assert_eq!(shown[1].cannot, None);

    // One whose stepover, kept, is wider than the new tool.
    let new = library("flat-tiny", flat("b", 0.01, vec![]));
    let shown = doc.replacing(OLD, &new, &[]).unwrap().operations;
    assert!(
        shown
            .iter()
            .any(|o| (o.cannot.as_deref()).is_some_and(|c| c.contains("stepover")))
    );
}

/// An operation boring the holes of pins keeps its tool where the new one
/// cannot bore them, since the app would choose it one that can.
#[test]
fn pin_holes_keep_a_tool_that_can_bore_them() {
    use camcraft_core::job::{Locate, Pins, Setup};
    let mut doc = example();
    let mut back = Setup::new("back");
    back.starts_from = Some("top".into());
    back.locate = Locate::Pins(Pins {
        pin: 8.0,
        ..Pins::default()
    });
    doc.job.setups.push(back);
    doc.job.setups[0].operations[0].locates = Some("back".into());
    let shown = |doc: &Document, diameter: f64| {
        let new = library("new", flat("a", diameter, vec![]));
        doc.replacing(OLD, &new, &[]).unwrap().operations
    };
    let ops = shown(&doc, 12.0);
    assert!(ops[0].fixed && !ops[1].fixed);
    let why = ops[0].cannot.as_deref().unwrap();
    assert!(why.contains("too wide to bore"), "{why}");
    assert!(!shown(&doc, 7.0)[0].fixed);
}

/// Nothing is replaced where nothing is chosen, or by the tool itself, and
/// looking at what would be done changes nothing.
#[test]
fn nothing_to_replace_changes_nothing() {
    let mut doc = example();
    let was = doc.job.clone();
    let new = library("flat-8", flat("a", 8.0, vec![]));
    doc.replacing(OLD, &new, &both()).unwrap();
    assert_eq!(doc.replace_tool(OLD, &new, &[]), None);
    assert_eq!(
        doc.replace_tool(OLD, &NewTool::OfJob(OLD.into()), &both()),
        None
    );
    assert_eq!(doc.replace_tool("none", &new, &both()), None);
    assert_eq!(doc.job, was);
}
