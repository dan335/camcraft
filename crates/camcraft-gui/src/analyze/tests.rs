use camcraft_job::tool_shape::{Cutter, Flat};
use camcraft_job::{Job, Motion};
use camcraft_sim::stock::Stock;
use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
use camcraft_toolpath::load::{Reading, Recorder, STATES};
use camcraft_toolpath::path::motion::{Planned, plan};
use camcraft_toolpath::path::simadapt::sim_moves_of;
use camcraft_toolpath::path::toolpath::{MoveKind, MoveRole, Toolpath};
use glam::{DVec3, dvec2, dvec3};

use super::panel::bars::bars;
use super::panel::figures::figure_rows;
use super::panel::graphs::nice;
use super::series::{Axis, Columns, Trace};
use super::summary::Summary;
use super::*;
use crate::document::{generate_finely, opened_on};
use crate::test_jobs::{run_setup_zero, run_setup_zero_finely};
use camcraft_ui::measure::Measure;
use camcraft_view::scene::{Contact, Cut, Made, OpSpan, Playhead, Scene, Segment};

fn repo(path: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// Two operations on a real part, their tools giving their flutes and
/// spindle speeds, on a machine that says how it moves.
const JOB: &str = r#"
version = 3
tolerance = 0.1
[machines.router]
motion = { top_speed = [15000.0, 15000.0, 7500.0], acceleration = [500.0, 500.0, 500.0], junction_deviation = 0.01 }
[tools.flat]
kind = "flat"
diameter = 4.0
flutes = 2
rpm = 18000
[tools.ball]
kind = "ball"
diameter = 3.0
flutes = 2
rpm = 18000
[[model]]
name = "hinge"
path = "fixtures/step/hinge_jig.step"
[[stock]]
name = "block"
kind = "around-models"
margin = [2.0, 2.0, 2.0]
[[setup]]
name = "top"
models = ["hinge"]
stocks = ["block"]
[[setup.operation]]
name = "rough"
strategy = "pocket-clearing"
tool = "flat"
passes = { stepdown = 4.0, stepover = 2.0, feed = 1800.0, stock_to_leave = { radial = 0.3, axial = 0.3 } }
[[setup.operation]]
name = "finish"
strategy = "parallel"
tool = "ball"
passes = { stepover = 2.0, feed = 2000.0 }
[[output]]
name = "router"
machine = "router"
[[output.setup]]
name = "top"
"#;

/// The number after `after` in `line`.
fn number_after(line: &str, after: &str) -> f64 {
    let rest = &line[line.find(after).unwrap() + after.len()..];
    let digits: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    digits.parse().unwrap()
}

/// The three shares after `after` in `line`: `24% below, 76% inside and 0%`.
fn shares_after(line: &str, after: &str) -> [f64; 3] {
    let rest = &line[line.find(after).unwrap() + after.len()..];
    let mut out = [0.0; 3];
    for (slot, part) in out.iter_mut().zip(rest.split('%').take(3)) {
        let digits: String = part.chars().filter(char::is_ascii_digit).collect();
        *slot = digits.parse::<f64>().unwrap() / 100.0;
    }
    out
}

/// The figures for the whole setup add up to what the run's report says of
/// each operation: the time on the machine and at the set feeds, the
/// distance at a feed, the material removed, the chips' shares of the time
/// in material and the largest chip; and one operation's are its own.
#[test]
fn the_figures_agree_with_the_runs_report() {
    let job: Job = crate::test_jobs::read(JOB).unwrap();
    let ran = run_setup_zero(&job, &repo(""));
    let scene = crate::from_run::scene_of(
        &job,
        &job.setups[0],
        job.first_machine(0),
        (&ran.result, &ran.prepared.fixtures),
    );
    let motion = job.machines["router"].motion.unwrap();
    let ops = &ran.result.operations;
    let planned: Vec<Planned> = ops.iter().map(|o| plan(&o.path, &motion)).collect();

    let s = Summary::of(&scene, &Axis::of(&scene, &[0, 1]));
    let real: f64 = planned.iter().map(Planned::seconds).sum();
    let asked: f64 = planned.iter().map(Planned::asked_seconds).sum();
    assert!(
        (s.time - real).abs() <= 1e-6 * real,
        "{} against {real}",
        s.time
    );
    assert!((s.asked.unwrap() - asked).abs() <= 1e-6 * asked);
    let fed: f64 = ops
        .iter()
        .flat_map(|o| o.path.steps())
        .filter_map(|(from, m)| Some((from?, m)))
        .filter(|(_, m)| m.role != MoveRole::Rapid)
        .map(|(from, m)| m.length(from))
        .sum();
    assert!((s.fed - fed).abs() <= 1e-9 * fed, "{} against {fed}", s.fed);
    let removed: f64 = ops.iter().map(|o| o.sim.removed_mm3).sum();
    assert!((s.removed - removed).abs() <= 1e-4 * removed);

    // The chips, from the report's lines: minutes in material to a tenth,
    // shares to a whole percent.
    let lines: Vec<&String> = ops
        .iter()
        .map(|o| {
            ran.notes
                .iter()
                .find(|n| n.starts_with(&format!("{}: chips at the speeds reached", o.name)))
                .unwrap()
        })
        .collect();
    let chips = s.chips.as_ref().unwrap();
    let minutes: Vec<f64> = lines.iter().map(|l| number_after(l, "cutting ")).collect();
    let all: f64 = minutes.iter().sum();
    assert!((s.material.unwrap() / 60.0 - all).abs() <= 0.05 * 2.0 + 1e-9);
    for (j, state) in STATES.iter().enumerate() {
        let said: f64 = lines
            .iter()
            .zip(&minutes)
            .map(|(l, min)| shares_after(l, "of that time ")[j] * min)
            .sum::<f64>()
            / all;
        let ours = chips.seconds.share(*state);
        assert!(
            (ours - said).abs() <= 0.01,
            "{state:?}: {ours} against {said}"
        );
    }
    let largest = lines
        .iter()
        .map(|l| number_after(l, "; largest "))
        .fold(0.0, f64::max);
    assert_eq!(
        format!("{:.3}", chips.largest.unwrap().0),
        format!("{largest:.3}")
    );
    // The time by thickness is the time in material.
    let by: f64 = chips.by_thickness.iter().sum();
    assert!((by - chips.seconds.total()).abs() <= 1e-6 * by);
    let b = bars(chips, 300.0);
    assert!((b.shares.iter().sum::<f64>() - 1.0).abs() < 1e-9);

    // One operation's are its own.
    let one = Summary::of(&scene, &Axis::of(&scene, &[1]));
    assert!((one.time - planned[1].seconds()).abs() <= 1e-6 * planned[1].seconds());
    assert!((one.removed - ops[1].sim.removed_mm3).abs() <= 1e-4 * ops[1].sim.removed_mm3);
    assert!(one.time < s.time && one.removed < s.removed);

    // No row of the figures is blank.
    for (label, lines, _) in figure_rows(&s, &scene, Measure::Metric) {
        assert!(
            lines.iter().all(|l| !l.is_empty()) && !lines.is_empty(),
            "{label}"
        );
    }
}

/// Where the stock gives a grain, the figures say how the finish meets it,
/// and nothing of the roughing, whose walls are cut again; where it gives
/// none, they have no grain row at all, as before.
#[test]
fn the_grain_row_is_for_finishes_on_a_grain() {
    let scene_of = |text: &str| {
        let job: Job = crate::test_jobs::read(text).unwrap();
        let ran = run_setup_zero(&job, &repo(""));
        crate::from_run::scene_of(
            &job,
            &job.setups[0],
            job.first_machine(0),
            (&ran.result, &ran.prepared.fixtures),
        )
    };
    let plain = scene_of(JOB);
    let s = Summary::of(&plain, &Axis::of(&plain, &[0, 1]));
    assert!(!s.grained && s.grain.is_empty());
    assert!(
        figure_rows(&s, &plain, Measure::Metric)
            .iter()
            .all(|r| r.0 != "grain")
    );

    let grained = JOB.replace(
        "margin = [2.0, 2.0, 2.0]",
        "margin = [2.0, 2.0, 2.0]\nmaterial = { kind = \"hardwood\", grain = \"x\" }",
    );
    let scene = scene_of(&grained);
    assert!(scene.grained);
    let s = Summary::of(&scene, &Axis::of(&scene, &[0, 1]));
    assert_eq!(s.grain.len(), 1, "the finish alone");
    let (op, g, eased, _, _) = s.grain[0];
    assert_eq!(op, 1);
    assert!(eased.is_none(), "not asked");
    assert!(g.in_material > 0.0);
    let parts = g.with + g.neutral + g.against;
    assert!((parts - g.in_material).abs() < 1e-6 * g.in_material.max(1.0));
    let rows = figure_rows(&s, &scene, Measure::Metric);
    let grain = rows.iter().find(|r| r.0 == "grain").unwrap();
    assert_eq!(grain.1.len(), 1);
    assert!(grain.1[0].starts_with("2. finish: "), "{:?}", grain.1);
    assert!(!grain.1[0].contains("eased"), "{:?}", grain.1);

    // Asked to use the grain's direction, the row says what easing did,
    // and what the floor held, its tool's flutes and speed given.
    let eased = grained.replace(
        "passes = { stepover = 2.0, feed = 2000.0 }",
        "passes = { stepover = 2.0, feed = 2000.0, use_grain = true }",
    );
    let scene = scene_of(&eased);
    let s = Summary::of(&scene, &Axis::of(&scene, &[0, 1]));
    let e = s.grain[0].2.unwrap();
    assert!(e.floor);
    let rows = figure_rows(&s, &scene, Measure::Metric);
    let grain = rows.iter().find(|r| r.0 == "grain").unwrap();
    assert!(grain.1[0].contains("; eased "), "{:?}", grain.1);
}

/// A tool that does not say its flutes: the figures say why there are no
/// chips, and the time in material is still read.
#[test]
fn no_flutes_says_why() {
    let mut job: Job = crate::test_jobs::read(JOB).unwrap();
    job.tools.get_mut("flat").unwrap().flutes = None;
    let ran = run_setup_zero(&job, &repo(""));
    let scene = crate::from_run::scene_of(
        &job,
        &job.setups[0],
        job.first_machine(0),
        (&ran.result, &ran.prepared.fixtures),
    );
    let s = Summary::of(&scene, &Axis::of(&scene, &[0]));
    assert!(s.chips.is_none());
    assert_eq!(
        s.no_chips,
        vec![(0, "the tool's flutes are not set".into())]
    );
    let material = s.material.unwrap();
    assert!(
        material > 0.0 && material < s.time,
        "{material} of {}",
        s.time
    );
    let rows = figure_rows(&s, &scene, Measure::Metric);
    let chips = rows.iter().find(|r| r.0 == "chips").unwrap();
    assert_eq!(
        chips.1,
        vec!["1. rough: none, the tool's flutes are not set"]
    );
    // Read with one that has them, the shares say whose they are.
    let both = Summary::of(&scene, &Axis::of(&scene, &[0, 1]));
    let rows = figure_rows(&both, &scene, Measure::Metric);
    let chips = rows.iter().find(|r| r.0 == "chips").unwrap();
    assert!(chips.1[0].starts_with("of 2. finish: "), "{:?}", chips.1);
    assert_eq!(chips.1[2], "1. rough: none, the tool's flutes are not set");
}

/// The made-up slot's tool: a 6 mm flat end mill of two flutes.
const R: f64 = 3.0;

/// A straight slot 3 mm deep at a steady 3000 mm/min, in 1 mm moves, on a
/// machine that speeds up and slows down: down in air beside the block, then
/// along through it, then up.
fn slot() -> Scene {
    slot_at(3000.0, true)
}

/// [`slot`] cut at `feed`, on the machine where `machine`, else timed at
/// the set feeds.
fn slot_at(feed: f64, machine: bool) -> Scene {
    let mut s = Stock::block(dvec2(-40.0, -20.0), dvec2(40.0, 20.0), 0.0, -20.0, 0.1).unwrap();
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(-50.0, 0.0, 5.0)).unwrap();
    path.feed_to(dvec3(-50.0, 0.0, -3.0), MoveRole::Plunge, 1000.0)
        .unwrap();
    for x in -49..=30 {
        path.feed_to(dvec3(f64::from(x), 0.0, -3.0), MoveRole::Cut, feed)
            .unwrap();
    }
    path.feed_to(dvec3(30.0, 0.0, 5.0), MoveRole::Retract, 1000.0)
        .unwrap();
    let flat: Cutter = Flat::new(R).unwrap().into();
    let tool = EffectiveTool::of(&flat, Allowance::none()).unwrap();
    let mut rec = Recorder::new(&flat, Some(2), &s).unwrap();
    let mut read = Reading::new(Some(&mut rec), path.moves(), 0);
    s.sweep_watched(&sim_moves_of(path.moves()), &tool, &mut read);
    let met = rec.finish();
    let motion = Motion {
        top_speed: [15000.0, 15000.0, 5000.0],
        acceleration: [700.0; 3],
        junction_deviation: 0.006,
    };
    let mut scene = Scene {
        machine: machine.then(|| "router".into()),
        ..Scene::default()
    };
    scene.add_operation(&Made {
        name: "slot",
        path: &path,
        met: Some(&met),
        rpm: 18000,
        tool: None,
        tool_name: None,
        machine: None,
        allowance: f64::INFINITY,
        motion: machine.then_some(&motion),
        asked: None,
        material: None,
        fixtures: None,
        bend_limit: 0.025,
        dwell: 0.0,
        bottoms: Vec::new(),
        grain: None,
        eased: None,
        surface: None,
        walls: None,
        ways: None,
    });
    scene.finish();
    scene
}

/// The slot's graphs, read: level at the worked values along the middle of
/// the slot, the chip `f / (rpm · flutes)` across a full slot, the speed the
/// feed, 3 mm deep, all the bit wide, taking the bit's width by the depth
/// by the feed a minute; rising from the motion where it starts.
#[test]
fn a_steady_slot_reads_level_at_its_worked_values() {
    let scene = slot();
    let axis = Axis::of(&scene, &[0]);
    let width = 400;
    let cols = Columns::of(&scene, &axis, width);
    let fz = 3000.0 / (18000.0 * 2.0);
    let removal = 2.0 * R * 3.0 * 3000.0;
    // The middle of the slot: the moves from x = -30 to 20, well inside the
    // block and clear of where the machine speeds up and slows down.
    let at = |x: f64| {
        let i = scene
            .segments
            .iter()
            .position(|s| s.role == MoveRole::Cut && (s.b.x - x).abs() < 1e-9)
            .unwrap();
        scene.segments[i].ends_at
    };
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let column = |t: f64| ((t / axis.length) * width as f64).floor() as usize;
    let (first, last) = (column(at(-29.0)), column(at(20.0)));
    assert!(last > first + 20, "{first} to {last}");
    let near = |v: Option<(f32, f32)>, want: f64, by: f64, what: &str, i: usize| {
        let (lo, hi) = v.unwrap_or_else(|| panic!("{what}: nothing in column {i}"));
        for got in [lo, hi] {
            assert!(
                (f64::from(got) - want).abs() <= by * want,
                "{what} in column {i}: {got} against {want}"
            );
        }
    };
    // The removal is taken over stretches of a quarter second, the last
    // taking in what is left as the machine slows to a stop at the slot's
    // end: held to the worked value short of that.
    let steady = column(at(5.0));
    for i in first..=last {
        let c = &cols.columns[i];
        if i <= steady {
            near(c.of(Trace::Removal), removal, 0.03, "removal", i);
        }
        near(c.of(Trace::Chip), fz, 0.01, "chip", i);
        near(c.of(Trace::Reached), 3000.0, 0.001, "speed", i);
        near(c.of(Trace::Asked), 3000.0, 1e-9, "feed asked", i);
        near(c.of(Trace::Depth), 3.0, 0.01, "depth", i);
        near(c.of(Trace::Width), 1.0, 1e-6, "width", i);
    }
    // Rising from the motion where the cut starts: slower, and so thinner,
    // than along the middle.
    let start = column(at(-49.0));
    let reached = cols.columns[start].of(Trace::Reached).unwrap().0;
    assert!(f64::from(reached) < 0.9 * 3000.0, "{reached}");
    assert!(f64::from(cols.least(Trace::Chip).unwrap()) < 0.9 * fz);
    // The plunge beside the block is in air: a gap in the cutting graphs.
    let air = cols
        .columns
        .iter()
        .find(|c| c.any && c.of(Trace::Chip).is_none());
    assert!(air.is_some(), "no gap where the tool is in air");
    assert!(
        air.unwrap().of(Trace::Height).is_some(),
        "the height runs on"
    );
}

/// A move of a moment among long ones keeps its peak in a column at any
/// width: a pixel holds the least and the most of its moves.
#[test]
fn a_one_move_peak_shows_at_any_width() {
    let cut = |chip: f32| Cut {
        contact: Contact::Material,
        chip: Some(chip),
        depth: 1.0,
        ..Cut::default()
    };
    let mut segments = Vec::new();
    let mut t = 0.0;
    for i in 0..1000 {
        let (seconds, chip) = if i == 517 { (0.001, 0.5) } else { (1.0, 0.1) };
        t += seconds;
        segments.push(Segment {
            a: DVec3::ZERO,
            b: DVec3::X,
            kind: MoveKind::Linear,
            role: MoveRole::Cut,
            op: 0,
            feed: Some(1000.0),
            ends_at: t,
            paused: 0.0,
            cut: cut(chip),
        });
    }
    let scene = Scene {
        ops: vec![OpSpan {
            name: "made up".into(),
            tool: None,
            first: 0,
            count: segments.len(),
            cutter: Vec::new(),
            asked: None,
            diameter: 6.0,
            chips: None,
            power: None,
            sense: None,
            grain: None,
            eased: None,
            walls: None,
            ways: None,
        }],
        segments,
        ..Scene::default()
    };
    let axis = Axis::of(&scene, &[0]);
    for width in (1..=1200).step_by(7).chain([999, 1000, 1001, 4096]) {
        let cols = Columns::of(&scene, &axis, width);
        assert_eq!(cols.most(Trace::Chip), Some(0.5), "at {width}");
        assert_eq!(cols.least(Trace::Chip), Some(0.1), "at {width}");
        assert!(cols.columns.iter().all(|c| c.of(Trace::Chip).is_some()));
    }
}

/// Operations read run end to end on the axis, one not read between them
/// left out, and a time on it is the program's again.
#[test]
fn operations_run_end_to_end() {
    let scene = slot();
    let mut three = scene.clone();
    let one = scene.total_time();
    for op in 1..3u32 {
        let first = three.segments.len();
        let end = three.total_time();
        three
            .segments
            .extend(scene.segments.iter().map(|s| Segment {
                op,
                ends_at: s.ends_at + end,
                ..*s
            }));
        let span = OpSpan {
            first,
            ..three.ops[0].clone()
        };
        three.ops.push(span);
    }
    let axis = Axis::of(&three, &[0, 2]);
    assert_eq!(axis.sections.len(), 2);
    let third = axis.sections[1];
    assert!((third.at - one).abs() < 1e-9);
    assert!((third.start - 2.0 * one).abs() < 1e-9);
    assert!((axis.length - 2.0 * one).abs() < 1e-9);
    // A time in the third, on the axis, is the program's.
    assert!((axis.in_program(third.at + 1.0) - (third.start + 1.0)).abs() < 1e-9);
    assert_eq!(axis.on_axis(third.start + 1.0), Some(third.at + 1.0));
    // One not read is not on it.
    assert_eq!(axis.on_axis(one + 1.0), None);
    // Read alone, the third starts the axis.
    let alone = Axis::of(&three, &[2]);
    assert_eq!(alone.sections[0].at, 0.0);
}

/// The tab reads the operation selected in the tree alone, the whole setup
/// for anything else, and its own buttons pick others, never none.
#[test]
fn the_tab_follows_the_tree() {
    let mut p = Picked::default();
    p.follow(Some(1));
    assert_eq!(p.ops(3), vec![1]);
    p.toggle(2, 3);
    assert_eq!(p.ops(3), vec![1, 2]);
    p.follow(Some(1));
    assert_eq!(
        p.ops(3),
        vec![1, 2],
        "the same selection is not followed again"
    );
    p.toggle(1, 3);
    p.toggle(2, 3);
    assert_eq!(p.ops(3), vec![2], "never none");
    p.follow(None);
    assert_eq!(p.ops(3), vec![0, 1, 2]);
    p.toggle(0, 3);
    assert_eq!(p.ops(3), vec![1, 2]);
    p.toggle(0, 3);
    assert_eq!(
        p,
        Picked {
            ops: None,
            followed: Some(None),
            pressed: true,
            side_by_side: false,
        }
    );
    // It says what it reads, and what chose it.
    let name = |i: usize| format!("{}. op", i + 1);
    assert_eq!(p.says(3, name), "Reading the whole setup, as picked here.");
    p.follow(Some(0));
    assert_eq!(p.says(3, name), "Reading 1. op, selected in the tree.");
    p.toggle(2, 3);
    assert_eq!(
        p.says(3, name),
        "Reading 1. op and 3. op, as picked here; the tree has 1. op selected."
    );
    p.follow(None);
    assert_eq!(
        p.says(3, name),
        "Reading the whole setup, because no operation is selected in the tree."
    );
}

/// Two readings side by side: the same slot at 3000 and at 1500 mm/min,
/// timed at the set feeds. Worked by hand: 8 mm down and 8 mm up at 1000,
/// 0.96 s, and 80 mm along at the feed, 1.6 s or 3.2 s; so the second takes
/// 1.6 s longer, 62.5% more, feeds as far, 96 mm, and takes the same.
#[test]
fn a_slot_at_two_feeds_differs_by_its_time() {
    use super::compare::{Unit, rows};
    let (fast, slow) = (slot_at(3000.0, false), slot_at(1500.0, false));
    let of = |s: &Scene| Summary::of(s, &Axis::of(s, &[0]));
    let rows = rows(&of(&fast), &of(&slow));
    let row = |label: &str| *rows.iter().find(|r| r.label == label).unwrap();
    let time = row("time");
    assert!((time.first.unwrap() - 2.56).abs() < 1e-9, "{time:?}");
    assert!((time.second.unwrap() - 4.16).abs() < 1e-9);
    assert!((time.difference().unwrap() - 1.6).abs() < 1e-9);
    assert!((time.share().unwrap() - 0.625).abs() < 1e-9);
    assert_eq!(Unit::Time.write(1.6, Measure::Metric, true), "+0:02");
    let fed = row("fed");
    assert!(fed.difference().unwrap().abs() < 1e-9);
    assert!((fed.first.unwrap() - 96.0).abs() < 1e-9, "{fed:?}");
    let removed = row("removed");
    assert!(removed.share().unwrap().abs() < 1e-3, "{removed:?}");
    // A share's difference is in points, with no share of a share.
    let thin = row("thin");
    assert!(thin.share().is_none() && thin.difference().is_some());
    // What applies to neither is left out: nothing here is asked to cut one
    // way, finishes a surface, or goes down into material by a ramp.
    for gone in [
        "climb",
        "passes against",
        "finish past half",
        "entries",
        "down a helix",
    ] {
        assert!(rows.iter().all(|r| r.label != gone), "{gone}");
    }
    // What applies to one side only shows a dash, not a nought, on the
    // other.
    let mut entering = Summary::default();
    entering.sense.read = 1;
    entering.sense.entries = 3;
    let mut not = Summary::default();
    not.sense.read = 1;
    let one = super::compare::rows(&entering, &not);
    let entries = one.iter().find(|r| r.label == "entries").unwrap();
    assert_eq!((entries.first, entries.second), (Some(3.0), None));
    assert_eq!(entries.difference(), None);
    // A difference is a number with its sign, nothing more.
    assert_eq!(Unit::Count.write(-3.0, Measure::Metric, true), "-3");
    assert_eq!(Unit::Count.write(3.0, Measure::Metric, true), "+3");
    // Nothing has no sign, however it rounds.
    assert_eq!(Unit::Count.write(-0.2, Measure::Metric, true), "0");
    assert_eq!(Unit::Share.write(-0.001, Measure::Metric, true), "0 points");
    assert_eq!(Unit::Volume.write(-0.3, Measure::Metric, true), "0 mm³");
    assert_eq!(super::compare::percent(-0.001), "0%");
    assert_eq!(super::compare::percent(0.18), "+18%");
}

/// A reading kept holds the figures shown when it was kept, and its graphs'
/// columns, gathered to a width, are those drawn at that width; two
/// operations side by side each read as they do alone.
#[test]
fn a_kept_reading_is_what_was_shown() {
    let job: Job = crate::test_jobs::read(JOB).unwrap();
    let ran = run_setup_zero(&job, &repo(""));
    let scene = crate::from_run::scene_of(
        &job,
        &job.setups[0],
        job.first_machine(0),
        (&ran.result, &ran.prepared.fixtures),
    );
    let axis = Axis::of(&scene, &[0, 1]);
    let summary = Summary::of(&scene, &axis);
    let kept = super::compare::Kept::new("both".into(), summary.clone(), &axis, &scene);
    assert_eq!(kept.summary, summary);
    assert!((kept.length - axis.length).abs() < 1e-12);
    for width in [256, 512, 1024] {
        let drawn = Columns::of(&scene, &axis, width);
        let gathered = kept.fine.rebin(width);
        for (i, (a, b)) in drawn.columns.iter().zip(&gathered.columns).enumerate() {
            for t in super::series::TRACES {
                assert_eq!(a.of(t), b.of(t), "{t:?} at {i} of {width}");
                match (a.mean(t), b.mean(t)) {
                    (Some(x), Some(y)) => {
                        assert!(
                            (x - y).abs() <= 1e-4 * x.abs().max(1.0),
                            "{t:?} at {i}: {x} {y}"
                        );
                    }
                    (x, y) => assert_eq!(x, y),
                }
            }
        }
    }
    // Two side by side, each as it reads alone.
    let (first, second) = (super::Side::of(&scene, 0), super::Side::of(&scene, 1));
    for (side, op) in [(&first, 0), (&second, 1)] {
        assert_eq!(side.summary, Summary::of(&scene, &Axis::of(&scene, &[op])));
    }
    let rows = super::compare::rows(&first.summary, &second.summary);
    let time = rows.iter().find(|r| r.label == "time").unwrap();
    assert!((time.first.unwrap() + time.second.unwrap() - summary.time).abs() < 1e-6);
}

#[test]
fn scales_are_round() {
    assert_eq!(nice(0.125), 0.2);
    assert_eq!(nice(3.0), 5.0);
    assert_eq!(nice(2.0), 2.0);
    assert_eq!(nice(54.0), 100.0);
    assert_eq!(nice(21.0), 25.0);
    assert_eq!(nice(0.0), 1.0);
}

/// The example job as the pictures have it: its roughing's bit one flute,
/// its finishing's two, on machine 'router'; and the folder its models are
/// found from.
pub(crate) fn example_with_chips() -> (Job, std::path::PathBuf) {
    let dir = repo("examples");
    let text = std::fs::read_to_string(dir.join("rail-jig.camcraft"))
        .unwrap()
        .replace("\r\n", "\n")
        .replace("rpm = 16000\n", "rpm = 16000\nflutes = 1\n")
        .replace("rpm = 18000\n", "rpm = 18000\nflutes = 2\n")
        // Its machine, the router, said to move so.
        .replace(
            "post = \"masso\"\n",
            "post = \"masso\"\nmotion = { top_speed = [15000.0, 15000.0, 5000.0], \
             acceleration = [700.0, 700.0, 700.0], junction_deviation = 0.006 }\n",
        );
    (camcraft_session::parse_job(&text, "rail-jig").unwrap(), dir)
}

/// No stretch a removal rate is taken over, on a small part cut as the
/// example is, takes more than its own moves could: each the bit's width by
/// how deep it cut, along it, and the bit's own footprint down as far as it
/// falls. And none lasts less than [`RATE_OVER`] where its operation cuts that long in all.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn no_removal_rate_is_more_than_the_cut_allows() {
    use camcraft_view::scene::{RATE_OVER, stretches};
    let (job, _) = example_with_chips();
    let mut doc = opened_on(job, camcraft_geom::parts::nook::mesh());
    generate_finely(&mut doc, "top");
    let job = doc.job.clone();
    let ran = &doc.setups["top"].ran.as_ref().unwrap().ran;
    let scene = crate::from_run::scene_of(
        &job,
        &job.setups[0],
        job.first_machine(0),
        (&ran.result, &ran.prepared.fixtures),
    );
    for span in &scene.ops {
        let moves = &scene.segments[span.first..span.first + span.count];
        let start = scene.time_of(Playhead::at(span.first));
        let r = span.diameter / 2.0;
        let all: Vec<_> = stretches(moves, start);
        let cutting: f64 = all.iter().map(|s| s.2).sum();
        let mut worst: f64 = 0.0;
        for (ks, removed, seconds) in &all {
            let most: f64 = ks
                .iter()
                .map(|&k| {
                    let s = &moves[k];
                    let along = s.length();
                    let down = (s.a.z - s.b.z).max(0.0);
                    2.0 * r * f64::from(s.cut.depth) * along + std::f64::consts::PI * r * r * down
                })
                .sum();
            // A cell or two either way at each end of the stretch, as the
            // simulator lowers whole cells: within a twentieth.
            assert!(
                *removed <= 1.05 * most + 1.0,
                "{}: moves {:?}..: took {removed} mm3 in {seconds} s, at most {most}",
                span.name,
                ks.first()
            );
            if cutting >= RATE_OVER {
                assert!(
                    *seconds >= RATE_OVER,
                    "{}: a stretch of {seconds} s",
                    span.name
                );
            }
            worst = worst.max(removed / seconds * 60.0 / 1000.0);
        }
        println!("{}: fastest {worst:.1} cm3/min", span.name);
    }
}

/// The kind of a fed move, as the turns are counted by.
#[cfg(feature = "ui-snapshots")]
fn kind_of(s: &Segment) -> &'static str {
    match (s.role, s.kind) {
        (MoveRole::Cut, _) => "cut",
        (MoveRole::Lead, _) => "lead",
        (MoveRole::Transition, _) => "link",
        (MoveRole::Ramp, MoveKind::Arc(_)) => "helix",
        (MoveRole::Ramp, _) => "ramp",
        (MoveRole::Plunge, _) => "plunge",
        (MoveRole::Retract, _) => "retract",
        _ => "rapid",
    }
}

/// Where the example's roughing turns back in material, and its moves
/// shorter than the program's resolution on every kept job: a measurement,
/// run by hand, with a picture of one level's turns.
#[cfg(feature = "ui-snapshots")]
#[test]
#[ignore = "a measurement: prints the turns back and the moves under the resolution"]
fn turns_back_traced() {
    use std::collections::BTreeMap;
    let (job, dir) = example_with_chips();
    let ran = run_setup_zero_finely(&job, &dir);
    let scene = crate::from_run::scene_of(
        &job,
        &job.setups[0],
        job.first_machine(0),
        (&ran.result, &ran.prepared.fixtures),
    );
    let fed = |s: &Segment| s.feed.is_some();
    for (oi, span) in scene.ops.iter().enumerate() {
        let moves = &scene.segments[span.first..span.first + span.count];
        let len_class = |l: f64| {
            if l < 0.001 {
                "<0.001"
            } else if l < 0.01 {
                "0.001-0.01"
            } else if l < 0.1 {
                "0.01-0.1"
            } else {
                ">=0.1"
            }
        };
        let angle_class = |a: f64| {
            if a <= 120.0 {
                "90-120"
            } else if a <= 150.0 {
                "120-150"
            } else {
                ">150"
            }
        };
        let mut table: BTreeMap<(String, &str, &str), Vec<usize>> = BTreeMap::new();
        for k in 1..moves.len() {
            let (a, b) = (&moves[k - 1], &moves[k]);
            if !(fed(a) && fed(b) && a.cut.in_material() && b.cut.in_material()) {
                continue;
            }
            let out = (a.point_at(1.0) - a.point_at(0.999)).normalize_or_zero();
            let into = (b.point_at(0.001) - b.point_at(0.0)).normalize_or_zero();
            let (out, into) = match (a.kind, b.kind) {
                (MoveKind::Linear, MoveKind::Linear) => (
                    (a.b - a.a).normalize_or_zero(),
                    (b.b - b.a).normalize_or_zero(),
                ),
                _ => (out, into),
            };
            let cos = out.dot(into);
            if cos >= 0.0 {
                continue;
            }
            let angle = cos.clamp(-1.0, 1.0).acos().to_degrees();
            let shorter = a.length().min(b.length());
            table
                .entry((
                    format!("{} -> {}", kind_of(a), kind_of(b)),
                    len_class(shorter),
                    angle_class(angle),
                ))
                .or_default()
                .push(k);
        }
        println!(
            "turns back in the stock, {}: kind, shorter move, angle: count",
            span.name
        );
        for ((kinds, l, a), ks) in &table {
            println!("  {kinds:<16} {l:<11} {a:<8} {}", ks.len());
        }
        let show = |what: &str, ks: &[usize]| {
            println!("  {what}:");
            for &k in ks.iter().take(5) {
                let (a, b) = (&moves[k - 1], &moves[k]);
                println!(
                    "    move {} ({}) {:.4} mm, then {} ({}) {:.4} mm, at {:.4},{:.4},{:.4}; depth {:.2}, removed {:.3}",
                    k,
                    kind_of(a),
                    a.length(),
                    k + 1,
                    kind_of(b),
                    b.length(),
                    a.b.x,
                    a.b.y,
                    a.b.z,
                    b.cut.depth,
                    b.cut.removed
                );
            }
        };
        if let Some(((kinds, l, a), ks)) = table.iter().max_by_key(|(_, ks)| ks.len()) {
            show(&format!("the biggest class, {kinds} {l} {a}"), ks);
        }
        let links: Vec<usize> = table
            .iter()
            .filter(|((k, _, _), _)| k.ends_with("-> link"))
            .flat_map(|(_, ks)| ks.iter().copied())
            .collect();
        show("into a link", &links);
        for &k in links.iter().take(3) {
            let l = &moves[k];
            let next = moves.get(k + 1);
            println!(
                "    link {k}: {:.4},{:.4},{:.4} -> {:.4},{:.4},{:.4}, then {:?}",
                l.a.x,
                l.a.y,
                l.a.z,
                l.b.x,
                l.b.y,
                l.b.z,
                next.map(|n| (kind_of(n), n.length()))
            );
        }

        if oi > 0 {
            continue;
        }
        // One level's path, from above, its turns back marked.
        let all: Vec<usize> = table.values().flatten().copied().collect();
        let mut levels: BTreeMap<i64, usize> = BTreeMap::new();
        for &k in &all {
            #[allow(clippy::cast_possible_truncation)]
            let z = (moves[k].a.z * 1000.0).round() as i64;
            *levels.entry(z).or_default() += 1;
        }
        let (&level, count) = levels.iter().max_by_key(|(_, n)| **n).unwrap();
        #[allow(clippy::cast_precision_loss)]
        let z = level as f64 / 1000.0;
        println!("the picture: the level at Z{z:.3}, {count} turns back");
        let on = |s: &Segment| (s.a.z - z).abs() < 1e-6 && (s.b.z - z).abs() < 1e-6;
        let (mut lo, mut hi) = (dvec2(f64::MAX, f64::MAX), dvec2(f64::MIN, f64::MIN));
        for s in moves.iter().filter(|s| on(s)) {
            for p in [s.a, s.b] {
                lo = lo.min(p.truncate());
                hi = hi.max(p.truncate());
            }
        }
        let size = 1400u32;
        let scale = f64::from(size - 40) / (hi - lo).max_element().max(1e-9);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let px = |p: DVec3| {
            (
                (20.0 + (p.x - lo.x) * scale) as i64,
                (f64::from(size) - 20.0 - (p.y - lo.y) * scale) as i64,
            )
        };
        let mut img = image::RgbImage::from_pixel(size, size, image::Rgb([20, 20, 24]));
        let mut dot = |(x, y): (i64, i64), c: [u8; 3], r: i64| {
            for dx in -r..=r {
                for dy in -r..=r {
                    if let (Ok(x), Ok(y)) = (u32::try_from(x + dx), u32::try_from(y + dy))
                        && x < size
                        && y < size
                    {
                        img.put_pixel(x, y, image::Rgb(c));
                    }
                }
            }
        };
        for s in moves.iter().filter(|s| on(s) && fed(s)) {
            let c = if s.role == MoveRole::Transition {
                [80, 160, 255]
            } else {
                [110, 110, 110]
            };
            let n = (s.length() * scale).ceil().max(1.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            for j in 0..=(n as u32) {
                dot(px(s.point_at(f64::from(j) / n)), c, 0);
            }
        }
        for &k in all.iter().filter(|&&k| on(&moves[k])) {
            let into_link = moves[k].role == MoveRole::Transition;
            dot(
                px(moves[k].a),
                if into_link {
                    [255, 200, 0]
                } else {
                    [255, 60, 60]
                },
                3,
            );
        }
        let path = repo("target/ui-snapshots/turns_back_level.png");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        img.save(&path).unwrap();
        println!("wrote {}", path.display());
    }
}

/// How many moves of each operation, on the example and the kept jobs, are
/// shorter than the program's resolution, and of those how many the post
/// leaves out, every axis rounding to where the machine already is, and how
/// many it writes, a step of one unit of its last place: a measurement.
#[test]
#[ignore = "a measurement: counts the moves under the program's resolution"]
fn moves_under_the_resolution() {
    let mut jobs = vec![("example", example_with_chips())];
    for file in [
        "examples/sheet.camcraft",
        "fixtures/jobs/dish.camcraft",
        "fixtures/jobs/ops-3d.camcraft",
        "fixtures/jobs/passes.camcraft",
        "fixtures/jobs/slotted.camcraft",
    ] {
        let path = repo(file);
        let job = camcraft_session::read_job(&path).unwrap();
        jobs.push((file, (job, camcraft_session::files::fs::job_dir(&path))));
    }
    for (name, (job, dir)) in &jobs {
        let Some(r) = camcraft_session::checks::sense::resolution_of(job, 0, job.first_machine(0))
        else {
            println!("{name}: its post is not built in");
            continue;
        };
        let ran = run_setup_zero_finely(job, dir);
        #[allow(clippy::cast_possible_truncation)]
        let round = |v: f64| (v / r).round() as i64;
        for op in &ran.result.operations {
            let (mut under, mut dropped, mut all) = (0, 0, 0);
            let mut at: Option<DVec3> = None;
            for (from, m) in op.path.steps() {
                let Some(from) = from else {
                    at = Some(m.to);
                    continue;
                };
                all += 1;
                if m.length(from) < r {
                    under += 1;
                    let prev = at.unwrap_or(from);
                    if (round(prev.x), round(prev.y), round(prev.z))
                        == (round(m.to.x), round(m.to.y), round(m.to.z))
                    {
                        dropped += 1;
                    }
                }
                at = Some(m.to);
            }
            println!(
                "{name} ({} mm): {}: {under} of {all} moves under it; the post leaves out {dropped} and writes {} as a step of its last place",
                r,
                op.name,
                under - dropped
            );
        }
    }
}

/// Whether a job's paths make sense, each operation's figures as the tab
/// says them and its notes: a measurement, run by hand on the job the
/// environment's `CAMCRAFT_SENSE_JOB` names.
#[test]
#[ignore = "a measurement: CAMCRAFT_SENSE_JOB names the job"]
fn sense_of_a_job() {
    let Ok(file) = std::env::var("CAMCRAFT_SENSE_JOB") else {
        return;
    };
    let path = std::path::PathBuf::from(file);
    let job = camcraft_session::read_job(&path).unwrap();
    let ran = run_setup_zero_finely(&job, &camcraft_session::files::fs::job_dir(&path));
    let scene = crate::from_run::scene_of(
        &job,
        &job.setups[0],
        job.first_machine(0),
        (&ran.result, &ran.prepared.fixtures),
    );
    for (i, span) in scene.ops.iter().enumerate() {
        println!("== {}. {}", i + 1, span.name);
        let s = Summary::of(&scene, &Axis::of(&scene, &[i]));
        for (label, lines, _) in super::panel::figures::sense_rows(&s, &scene, Measure::Metric) {
            println!("  {label}: {}", lines.join("; "));
        }
        if let Some(sense) = &span.sense {
            let shares: Vec<String> = sense
                .entries
                .iter()
                .map(|e| {
                    format!(
                        "{}{:.1}%",
                        if e.helix { "h" } else { "r" },
                        100.0 * e.removed / e.own.max(1e-9)
                    )
                })
                .collect();
            println!("  entries, took of own body: {}", shares.join(" "));
        }
        for g in ran.checks.groups.iter().filter(|g| g.op == Some(i)) {
            for f in g.findings.iter().filter(|f| f.code >= "CC241") {
                println!("  {} {}", f.code, f.message);
            }
        }
    }
}

/// The slot cut twice along its length, lifting at its end and going back
/// across to its start; with a clamp standing beside the slot, the way
/// straight back comes within its clearance: the lift is one the clamp
/// forced, not one that could have stayed down, as the checks' CC243 counts
/// it, and the Analyze tab counts it so too.
#[test]
fn a_lift_a_fixture_forced_could_not_have_stayed_down() {
    use camcraft_geom::synthetic::cuboid;
    use camcraft_job::{ToolKind, ToolSpec};
    use camcraft_toolpath::cutter::assembly::Assembly;
    use camcraft_toolpath::fixtures::{Fixtures, PlacedFixture};
    use camcraft_toolpath::load::sense::Asked;

    let mut s = Stock::block(dvec2(-40.0, -20.0), dvec2(40.0, 20.0), 0.0, -20.0, 0.1).unwrap();
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(-30.0, 0.0, 5.0)).unwrap();
    for _ in 0..2 {
        path.feed_to(dvec3(-30.0, 0.0, -3.0), MoveRole::Plunge, 1000.0)
            .unwrap();
        for x in -29..=30 {
            path.feed_to(dvec3(f64::from(x), 0.0, -3.0), MoveRole::Cut, 2000.0)
                .unwrap();
        }
        path.feed_to(dvec3(30.0, 0.0, 5.0), MoveRole::Retract, 1000.0)
            .unwrap();
        path.rapid_to(dvec3(-30.0, 0.0, 5.0)).unwrap();
    }
    let flat: Cutter = Flat::new(R).unwrap().into();
    let tool = EffectiveTool::of(&flat, Allowance::none()).unwrap();
    let mut rec = Recorder::new(&flat, Some(2), &s).unwrap();
    let mut read = Reading::new(Some(&mut rec), path.moves(), 0);
    s.sweep_watched(&sim_moves_of(path.moves()), &tool, &mut read);
    let met = rec.finish();
    // A clamp 7 mm beside the slot's middle, standing 10 mm above the
    // block, its clearance 5 mm: the tool's edge passes 4 mm from it.
    let clamp = [PlacedFixture {
        name: "clamp".into(),
        clearance: 5.0,
        mesh: cuboid(dvec3(-5.0, 7.0, -20.0), dvec3(5.0, 15.0, 10.0)),
    }];
    let fixtures = Fixtures::of(&clamp);
    let body = Assembly::of(
        &ToolSpec {
            kind: ToolKind::Flat,
            diameter: 2.0 * R,
            ..ToolSpec::default()
        },
        None,
    )
    .body(0.0, 0.0);
    let held = fixtures.held(&flat, &body, 0.0, 0.05).unwrap();
    let lifts = |clamped: bool| {
        let mut scene = Scene::default();
        scene.add_operation(&Made {
            name: "slot",
            path: &path,
            met: Some(&met),
            rpm: 18000,
            tool: None,
            tool_name: None,
            machine: None,
            allowance: f64::INFINITY,
            motion: None,
            asked: Some(Asked {
                direction: None,
                safe_distance: 2.0,
                finishing: false,
                drills: false,
                spindle: camcraft_job::SpindleDirection::Clockwise,
            }),
            material: None,
            fixtures: clamped.then_some(&held),
            bend_limit: 0.025,
            dwell: 0.0,
            bottoms: Vec::new(),
            grain: None,
            eased: None,
            surface: None,
            walls: None,
            ways: None,
        });
        scene.finish();
        let sense = scene.ops[0].sense.as_ref().unwrap();
        (sense.lifts.len(), sense.needless().count())
    };
    assert_eq!(lifts(false), (1, 1), "back along the slot cuts nothing");
    assert_eq!(lifts(true), (1, 0), "the clamp forced it");
}

/// In mild steel, on a spindle of 2.5 kW from 5030 rev/min, the figures say
/// the most power each operation asks as the run's report does, its torque
/// and share of the spindle's, and the most bend; the power graph's trace
/// reads each move's. In wood, the figures have no power row.
#[test]
fn the_power_agrees_with_the_runs_report() {
    use camcraft_job::{Material, MaterialKind};
    let mut job: Job = crate::test_jobs::read(JOB).unwrap();
    job.layouts[0].stocks[0].material = Some(Material::of(MaterialKind::Steel));
    let router = job.machines.get_mut("router").unwrap();
    router.max_rpm = Some(24_000);
    router.power = Some(2.5);
    router.rated_rpm = Some(5030);
    let ran = run_setup_zero(&job, &repo(""));
    let scene = crate::from_run::scene_of(
        &job,
        &job.setups[0],
        job.first_machine(0),
        (&ran.result, &ran.prepared.fixtures),
    );
    // 2.5 kW at 18 000 rev/min: 2.5 · 30 000 / (π · 18 000) N·m.
    let spindle = 2.5 * 30_000.0 / (std::f64::consts::PI * 18_000.0);
    for (k, op) in ran.result.operations.iter().enumerate() {
        let line = ran
            .notes
            .iter()
            .find(|n| {
                n.starts_with(&format!(
                    "{}: power at the speeds reached on machine 'router': most ",
                    op.name
                ))
            })
            .unwrap();
        let s = Summary::of(&scene, &Axis::of(&scene, &[k]));
        assert!(s.metal && s.no_power.is_empty(), "{:?}", s.no_power);
        let p = s.power.as_ref().unwrap();
        let (kw, nm, share, at) = p.most.unwrap();
        assert_eq!(at, k);
        assert_eq!(
            format!("{kw:.2}"),
            format!("{:.2}", number_after(line, ": most "))
        );
        assert_eq!(
            format!("{nm:.2}"),
            format!("{:.2}", number_after(line, " kW, "))
        );
        assert!((share.unwrap() - nm / spindle).abs() < 1e-9);
        assert_eq!(
            format!("{:.2}", p.typical.unwrap()),
            format!("{:.2}", number_after(line, "; typical "))
        );
        if let Some((mm, limit, _)) = p.most_bend {
            assert_eq!(
                format!("{mm:.3}"),
                format!("{:.3}", number_after(line, "bends its tool up to "))
            );
            // The roughing leaves stock, held to camcraft's 0.025 mm; the
            // finish to the job's tolerance.
            assert_eq!(limit, if k == 0 { 0.025 } else { 0.1 });
        }
        // The power graph's most is the most asked, to a float's width.
        let cols = Columns::of(&scene, &Axis::of(&scene, &[k]), 300);
        let most = f64::from(cols.most(Trace::Power).unwrap());
        assert!((most - kw).abs() <= 1e-6 * kw, "{most} against {kw}");
        let rows = figure_rows(&s, &scene, Measure::Metric);
        let power = rows.iter().find(|r| r.0 == "power").unwrap();
        assert!(
            power.1[0].starts_with(&format!("most {kw:.2} kW, {nm:.2} N·m, ")),
            "{:?}",
            power.1
        );
    }
    // Both read: the most of the two, and no middle added up over them.
    let both = Summary::of(&scene, &Axis::of(&scene, &[0, 1]));
    let p = both.power.unwrap();
    assert_eq!(p.ops, [0, 1]);
    assert_eq!(p.typical, None);

    // In wood, nothing of it.
    let wood: Job = crate::test_jobs::read(JOB).unwrap();
    let ran = run_setup_zero(&wood, &repo(""));
    let scene = crate::from_run::scene_of(
        &wood,
        &wood.setups[0],
        wood.first_machine(0),
        (&ran.result, &ran.prepared.fixtures),
    );
    let s = Summary::of(&scene, &Axis::of(&scene, &[0, 1]));
    assert!(!s.metal && s.power.is_none() && s.no_power.is_empty());
    assert!(
        figure_rows(&s, &scene, Measure::Metric)
            .iter()
            .all(|r| r.0 != "power")
    );
    let cols = Columns::of(&scene, &Axis::of(&scene, &[0, 1]), 300);
    assert_eq!(cols.most(Trace::Power), None);
    assert!(scene.segments.iter().all(|s| s.cut.power.is_none()));
}
