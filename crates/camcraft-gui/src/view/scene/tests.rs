use super::*;
use crate::test_jobs::run_setup_zero;
use camcraft_core::job::ToolKind;

fn repo(path: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

const JOB: &str = r#"
version = 3
tolerance = 0.1
[tools.flat]
kind = "flat"
diameter = 4.0
[tools.ball]
kind = "ball"
diameter = 3.0
number = 2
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
"#;

/// A real two-operation run on a real part, built once and shared by the tests
/// below. Parsed from a string, not a file: tests run in parallel, and a shared
/// temporary file is a race between one test writing it and another reading it.
fn scene() -> (Job, SetupResult, Scene) {
    static RUN: std::sync::OnceLock<(Job, SetupResult, Scene)> = std::sync::OnceLock::new();
    RUN.get_or_init(|| {
        let job: Job = toml::from_str(JOB).unwrap();
        let ran = run_setup_zero(&job, &repo(""));
        let scene = Scene::build(
            &job,
            &job.setups[0],
            job.first_machine(0),
            (&ran.result, &ran.prepared.fixtures),
        );
        (job, ran.result, scene)
    })
    .clone()
}

/// What the viewport draws for each operation is exactly its toolpath, move for
/// move and in order: the viewport's sibling of the CLI's one-path test.
#[test]
fn segments_are_each_operations_moves_in_machine_order() {
    let (_, result, scene) = scene();
    assert_eq!(scene.ops.len(), 2);
    let mut next = 0;
    for (i, (span, run)) in scene.ops.iter().zip(&result.operations).enumerate() {
        let moves = run.path.moves();
        assert!(
            moves.len() > 10,
            "{}: too few moves to mean anything",
            run.name
        );
        assert_eq!(span.first, next, "operations are contiguous, in order");
        assert_eq!(
            span.count,
            moves.len() - 1,
            "one segment per move after the first"
        );
        for (k, s) in scene.segments[span.first..span.first + span.count]
            .iter()
            .enumerate()
        {
            assert_eq!(s.a, moves[k].to);
            assert_eq!(s.b, moves[k + 1].to);
            assert_eq!(s.role, moves[k + 1].role);
            assert_eq!(s.feed, moves[k + 1].feed);
            assert_eq!(s.op as usize, i);
        }
        next += span.count;
    }
    assert_eq!(next, scene.segments.len());
    assert_eq!(
        scene.role_counts.iter().sum::<usize>(),
        scene.segments.len()
    );
}

/// No segment runs from the last move of one operation to the first of the next.
#[test]
fn no_segment_joins_two_operations() {
    let (_, result, scene) = scene();
    let end_of_rough = result.operations[0].path.moves().last().unwrap().to;
    let start_of_finish = result.operations[1].path.moves().first().unwrap().to;
    assert!(
        !scene
            .segments
            .iter()
            .any(|s| s.a == end_of_rough && s.b == start_of_finish),
        "a line was drawn across the tool change"
    );
}

/// The steep list is the core's own finding: its deepest drop per operation is
/// the one the run reported, and the ratio-steep count matches the core's.
#[test]
fn steep_descents_are_the_ones_the_core_found() {
    let (job, result, scene) = scene();
    for (i, run) in result.operations.iter().enumerate() {
        let allowance = job.setups[0].operations[i].max_cut_step();
        let mine: Vec<&Steep> = scene.steep.iter().filter(|s| s.op == i).collect();
        if run.deepest_cut_descent_mm > allowance {
            let deepest = mine.iter().map(|s| s.drop).fold(0.0, f64::max);
            assert!(
                (deepest - run.deepest_cut_descent_mm).abs() < 1e-9,
                "{}",
                run.name
            );
        } else {
            assert!(
                mine.is_empty(),
                "{}: listed moves the core did not flag",
                run.name
            );
        }
        for s in mine {
            let seg = &scene.segments[s.index];
            assert_eq!(seg.role, MoveRole::Cut);
            assert_eq!(seg.b, s.at);
            assert!(s.drop > allowance);
        }
        // Every continuous ratio-steep descent, whatever its depth, is what the
        // core counted: runs of steep cutting segments, counted here afresh.
        let span = &scene.ops[i];
        let mut runs = 0;
        let mut inside = false;
        for g in &scene.segments[span.first..span.first + span.count] {
            let fall = g.a.z - g.b.z;
            let steep = g.role == MoveRole::Cut
                && fall > 0.0
                && fall > (g.b.truncate() - g.a.truncate()).length() * PLUNGE_RATIO;
            if steep && !inside {
                runs += 1;
            }
            inside = steep;
        }
        assert_eq!(runs, run.steep_cut_descents, "{}", run.name);
    }
}

#[test]
fn machining_time_is_length_over_feed() {
    assert!((duration(100.0, Some(1000.0)) - 6.0).abs() < 1e-12);
    let rapid = duration(50.0, None);
    assert!((rapid - 50.0 / ASSUMED_RAPID * 60.0).abs() < 1e-12);
    let (_, _, scene) = scene();
    let mut last = 0.0;
    for s in &scene.segments {
        assert!(s.ends_at >= last, "time runs forwards");
        last = s.ends_at;
    }
    assert!(scene.total_time() > 0.0);
    // The operations' times are the program's: no time between them.
    let each: f64 = (0..scene.ops.len()).filter_map(|i| scene.op_time(i)).sum();
    assert!((each - scene.total_time()).abs() < 1e-6 * scene.total_time());
    assert!(scene.op_time(0).is_some_and(|t| t > 0.0));
    assert_eq!(scene.op_time(scene.ops.len()), None, "past the last");
    assert_eq!(clock(59.6), "1:00");
    assert_eq!(clock(3725.0), "1:02:05");
    // Not timed on a machine: an estimate, said so.
    assert_eq!(scene.machine, None);
    assert_eq!(scene.asked_time(), None);
    assert_eq!(scene.time_hover(None), "machining time, estimated");
}

/// Where the machine it is generated for says how it moves, every move takes
/// as long as it does on it, and the hover gives the time at the feeds asked
/// beside it.
#[test]
fn machining_time_is_the_machines_where_it_says_how_it_moves() {
    let (mut job, result, plain) = scene();
    let motion = camcraft_core::job::Motion {
        top_speed: [15000.0, 15000.0, 7500.0],
        acceleration: [500.0; 3],
        junction_deviation: 0.01,
    };
    job.machines.insert(
        "router".into(),
        Machine {
            motion: Some(motion),
            ..Machine::default()
        },
    );
    job.outputs.push(camcraft_core::job::NcProgram {
        setups: vec![camcraft_core::job::OutputSetup::new("top")],
        ..camcraft_core::job::NcProgram::new("router", "router")
    });
    let timed = Scene::build(&job, &job.setups[0], job.first_machine(0), (&result, &[]));
    assert_eq!(timed.segments.len(), plain.segments.len());
    assert_eq!(timed.machine.as_deref(), Some("router"));
    let planned: Vec<_> = result
        .operations
        .iter()
        .map(|o| plan(&o.path, &motion))
        .collect();
    let real: f64 = planned.iter().map(Planned::seconds).sum();
    let asked: f64 = planned.iter().map(Planned::asked_seconds).sum();
    assert!((timed.total_time() - real).abs() < 1e-6 * real);
    assert!((timed.asked_time().unwrap() - asked).abs() < 1e-6 * asked);
    assert!(real > asked, "the machine takes longer than its feeds say");
    for (i, p) in planned.iter().enumerate() {
        let t = timed.op_time(i).unwrap();
        assert!((t - p.seconds()).abs() < 1e-6 * p.seconds(), "{i}");
        assert_eq!(timed.ops[i].asked, Some(p.asked_seconds()));
    }
    assert_eq!(
        timed.time_hover(Some(90.0)),
        "machining time on machine 'router', speeding up and slowing down as it does; \
         1:30 at the feeds asked"
    );
}

/// A drilling of two holes on a machine that says how it moves, pausing at
/// each hole's bottom as `dwell` says.
fn drilled(dwell: &str) -> (Job, camcraft_session::Ran) {
    let text = format!(
        r#"
version = 3
tolerance = 0.05
[machines.router]
post = "masso"
motion = {{ top_speed = [5000.0, 5000.0, 5000.0], acceleration = [500.0, 500.0, 500.0], junction_deviation = 0.01 }}
[[output]]
name = "router"
machine = "router"
[[output.setup]]
name = "top"
[tools.drill]
kind = "drill"
diameter = 6.0
number = 5
rpm = 3000
[[model]]
name = "plate"
path = "fixtures/step/ops_2d.step"
[[stock]]
name = "block"
kind = "around-models"
margin = [5.0, 5.0, 0.0]
[[setup]]
name = "top"
models = ["plate"]
stocks = ["block"]
[[setup.operation]]
name = "drill"
strategy = "drill"
tool = "drill"
{dwell}
selection = {{ edges = [
  {{ model = "plate", index = 0, at = [-47.0, 35.0, 20.0] }},
  {{ model = "plate", index = 0, at = [-23.0, 35.0, 20.0] }},
] }}
linking = {{ plunge_feed = 300.0 }}
"#
    );
    let job: Job = toml::from_str(&text).unwrap();
    let ran = run_setup_zero(&job, &repo(""));
    (job, ran)
}

/// A drilling's pause at the bottom of each hole is in the app's time, on
/// the machine and at the feeds asked, as the run's report counts it: half a
/// second at each of two holes is a second more than its moves take.
#[test]
fn a_drillings_pauses_are_in_the_apps_time() {
    let scene_of = |dwell: &str| {
        let (job, ran) = drilled(dwell);
        assert_eq!(ran.machine.as_deref(), Some("router"));
        let scene = Scene::build(
            &job,
            &job.setups[0],
            ran.machine.as_deref(),
            (&ran.result, &ran.prepared.fixtures),
        );
        let report = camcraft_session::report::setup_report(&job, 0, &ran, true);
        (scene, report)
    };
    let (plain, _) = scene_of("");
    let (paused, report) = scene_of("dwell = 0.5");
    assert!((paused.total_time() - plain.total_time() - 1.0).abs() < 1e-9);
    assert!((paused.asked_time().unwrap() - plain.asked_time().unwrap() - 1.0).abs() < 1e-9);
    let machine = report.time.machine_s.unwrap();
    assert!((paused.total_time() - machine).abs() < 1e-9 * machine);
    let asked = report.time.asked_s;
    assert!((paused.asked_time().unwrap() - asked).abs() < 1e-9 * asked);
}

/// A drilling's pause is spent where it happens, at the bottom of each
/// hole: the move that reaches a bottom takes its own time and the pause,
/// every other move its own; through the pause the playhead's tool stands at
/// the bottom, and the material is cut to it; before, it is on its way down.
#[test]
fn a_drillings_pause_is_spent_at_each_holes_bottom() {
    let scene_of = |dwell: &str| {
        let (job, ran) = drilled(dwell);
        let scene = Scene::build(
            &job,
            &job.setups[0],
            ran.machine.as_deref(),
            (&ran.result, &ran.prepared.fixtures),
        );
        (scene, ran)
    };
    let (plain, _) = scene_of("");
    let (paused, ran) = scene_of("dwell = 0.5");
    let bottoms = camcraft_core::strategy::drilling::hole_bottoms(&ran.result.operations[0].path);
    assert_eq!(bottoms.len(), 2);
    assert_eq!(plain.segments.len(), paused.segments.len());
    let starts = |s: &Scene, i: usize| i.checked_sub(1).map_or(0.0, |j| s.segments[j].ends_at);
    let took = |s: &Scene, i: usize| s.segments[i].ends_at - starts(s, i);
    let first = paused.ops[0].first;
    // Segment `k` of an operation ends at its move `k + 1`.
    let at_bottom: Vec<usize> = bottoms.iter().map(|b| first + b - 1).collect();
    for i in 0..paused.segments.len() {
        let pause = if at_bottom.contains(&i) { 0.5 } else { 0.0 };
        assert_eq!(paused.segments[i].paused, pause, "{i}");
        assert!(
            (took(&paused, i) - took(&plain, i) - pause).abs() < 1e-9,
            "segment {i}: {} against {}",
            took(&paused, i),
            took(&plain, i)
        );
    }
    for &i in &at_bottom {
        let s = paused.segments[i];
        let bottom = s.b;
        // Through the pause, the tool stands at the bottom, and the
        // material is cut to it: the whole move made.
        for t in [s.ends_at - 0.45, s.ends_at - 0.25, s.ends_at - 0.05] {
            let p = paused.locate(t);
            assert_eq!(p.shown, i, "{t}");
            let (_, tip) = paused.cutter_at(p).unwrap();
            assert!(tip.distance(bottom) < 1e-9, "{t}: {tip} against {bottom}");
            assert_eq!(paused.target(p), (paused.position(i + 1), 0.0), "{t}");
        }
        // Half way through its moving time, it is half way down.
        let moving = took(&plain, i);
        let p = paused.locate(starts(&paused, i) + moving / 2.0);
        let (_, tip) = paused.cutter_at(p).unwrap();
        assert!(tip.distance(s.point_at(0.5)) < 1e-6, "{tip}");
        assert!(tip.distance(bottom) > 1e-3, "{tip}");
    }
}

/// [`JOB`], its tools giving their flutes and spindle speeds, on a machine
/// that says how it moves: the chips are worked out, at the speeds it reaches.
const JOB_CHIPS: &str = r#"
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
number = 2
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

/// The three numbers after `after` in `line`, each as a share: `100%, 0% and
/// 0%` as `[1, 0, 0]`.
fn shares_after(line: &str, after: &str) -> [f64; 3] {
    let rest = &line[line.find(after).unwrap() + after.len()..];
    let mut out = [0.0; 3];
    let numbers = rest.split('%').take(3).map(|p| {
        p.trim_start_matches([',', ' '])
            .trim_start_matches("and ")
            .trim()
    });
    for (slot, n) in out.iter_mut().zip(numbers) {
        let digits: String = n.chars().filter(|c| c.is_ascii_digit()).collect();
        *slot = digits.parse::<f64>().unwrap() / 100.0;
    }
    out
}

/// Each move keeps what the run read of it, and an operation's moves
/// together come to what the run's report says of its chips, as `camcraft
/// job --chips` prints it: the shares of its time and its length in material
/// below, inside and above the window, and its largest chip, on the move the
/// report names; what the simulator took on its moves is what the run
/// removed; and the fastest the machine goes on each is its plan's.
#[test]
fn each_move_keeps_its_chips_as_the_report_says_them() {
    let job: Job = toml::from_str(JOB_CHIPS).unwrap();
    let ran = run_setup_zero(&job, &repo(""));
    let scene = Scene::build(
        &job,
        &job.setups[0],
        job.first_machine(0),
        (&ran.result, &ran.prepared.fixtures),
    );
    let motion = job.machines["router"].motion.unwrap();
    for (i, op) in ran.result.operations.iter().enumerate() {
        let span = &scene.ops[i];
        let moves = &scene.segments[span.first..span.first + span.count];
        let line = ran
            .notes
            .iter()
            .find(|n| n.starts_with(&format!("{}: chips at the speeds reached", op.name)))
            .unwrap_or_else(|| panic!("no chips line for {}: {:?}", op.name, ran.notes));
        let mut seconds = [0.0f64; 3];
        let planned = plan(&op.path, &motion);
        for (k, s) in moves.iter().enumerate() {
            for (j, v) in s.cut.by_state.iter().enumerate() {
                seconds[j] += f64::from(*v);
            }
            let met = op.engagement.as_ref().unwrap().met(k + 1);
            assert_eq!(
                s.cut.in_material(),
                met.engaged(),
                "{} move {}",
                op.name,
                k + 1
            );
            assert_eq!(s.cut.removed, met.removed);
            let fastest = planned.moves()[k + 1].fastest();
            assert!(
                (f64::from(s.cut.reached.unwrap()) - fastest).abs() <= 1e-3 * fastest.max(1.0),
                "{} move {}",
                op.name,
                k + 1
            );
        }
        let all: f64 = seconds.iter().sum();
        assert!(all > 0.0, "{} met no material", op.name);
        let said = shares_after(line, "of that time ");
        for (j, s) in said.iter().enumerate() {
            assert!(
                (seconds[j] / all - s).abs() <= 0.005 + 1e-6,
                "{}: {:?} of {all} against {line}",
                op.name,
                seconds
            );
        }
        let Some(Ok(chips)) = &span.chips else {
            panic!("{}: no chips: {:?}", op.name, span.chips);
        };
        assert!(chips.machine);
        assert!((chips.seconds.total() - all).abs() <= 1e-4 * all);
        let largest = moves
            .iter()
            .filter_map(|s| s.cut.chip)
            .fold(0.0f32, f32::max);
        let at = chips.largest.unwrap();
        assert!(
            line.contains(&format!("; largest {:.3} mm", f64::from(largest))),
            "{}: largest {largest} against {line}",
            op.name
        );
        assert_eq!(moves[at.at - 1].cut.chip, Some(largest), "{}", op.name);
        // What the simulator took, move by move, is what the run removed.
        let took: f64 = moves.iter().map(|s| f64::from(s.cut.removed)).sum();
        assert!(
            (took - op.sim.removed_mm3).abs() <= 1e-4 * op.sim.removed_mm3,
            "{}: {took} against {}",
            op.name,
            op.sim.removed_mm3
        );
        // The shares of its length the report gives, from the operation's
        // own sums.
        let lengths = shares_after(line, "of that length ");
        for (j, state) in camcraft_core::load::STATES.iter().enumerate() {
            assert!((chips.length.share(*state) - lengths[j]).abs() <= 0.005 + 1e-6);
        }
    }
}

/// A run that does not read what the tools meet keeps nothing of it: no
/// move is in material or in air, and no operation has chips.
#[test]
fn a_run_not_read_keeps_nothing_of_it() {
    let (job, mut result, _) = scene();
    for op in &mut result.operations {
        op.engagement = None;
    }
    let unread = Scene::build(&job, &job.setups[0], job.first_machine(0), (&result, &[]));
    assert!(
        unread
            .segments
            .iter()
            .all(|s| s.cut.contact == Contact::Unread && s.cut.chip.is_none())
    );
    assert!(unread.ops.iter().all(|o| o.chips.is_none()));
    // The tools of `JOB` do not say their flutes: read, their moves are in
    // material or in air, and no chip is worked out.
    let (_, read, built) = scene();
    assert!(read.operations.iter().all(|o| o.engagement.is_some()));
    assert!(built.segments.iter().any(|s| s.cut.in_material()));
    assert!(built.segments.iter().any(|s| s.cut.contact == Contact::Air));
    assert!(built.segments.iter().all(|s| s.cut.chip.is_none()));
    assert!(
        built
            .ops
            .iter()
            .all(|o| o.chips == Some(Err(camcraft_core::load::Unknown::Flutes)))
    );
}

/// The playhead, as a replay position, counts the moves made in the operation
/// it is on, and lands exactly on each operation's end.
#[test]
fn playhead_positions_are_replay_positions() {
    let (_, result, scene) = scene();
    assert_eq!(scene.position(0), Position { op: 0, moves: 0 });
    assert_eq!(scene.position(1), Position { op: 0, moves: 2 });
    for (i, span) in scene.ops.iter().enumerate() {
        let end = scene.position(span.first + span.count);
        assert_eq!(end.op, i);
        assert_eq!(end.moves, result.operations[i].path.moves().len());
    }
}

/// Time and position are one: every playhead survives the round trip, and time
/// runs on across operations.
#[test]
fn a_playhead_is_a_time() {
    let (_, _, scene) = scene();
    let total = scene.segments.len();
    for shown in [
        0,
        1,
        7,
        scene.ops[1].first,
        scene.ops[1].first + 3,
        total - 1,
    ] {
        for fraction in [0.0, 0.25, 0.9] {
            let p = Playhead { shown, fraction };
            let back = scene.locate(scene.time_of(p));
            // A zero-length move has no time of its own to find again.
            let dur = scene.time_of(Playhead::at(shown + 1)) - scene.time_of(Playhead::at(shown));
            if dur > 1e-9 {
                assert_eq!(back.shown, shown, "{p:?}");
                assert!((back.fraction - fraction).abs() < 1e-6, "{p:?} -> {back:?}");
            }
        }
    }
    assert_eq!(scene.locate(-1.0), Playhead::at(0));
    assert_eq!(scene.locate(scene.total_time() + 1.0), Playhead::at(total));
    assert_eq!(
        scene.advance(Playhead::at(0), scene.total_time() * 2.0),
        Playhead::at(total)
    );
    assert_eq!(scene.advance(Playhead::at(total), -1e9), Playhead::at(0));
    // Across the tool change: from the end of roughing into finishing.
    let end = Playhead::at(scene.ops[1].first);
    let on = scene.advance(end, 1.0);
    assert!(scene.segments[on.shown].op == 1, "{on:?}");
    let back = scene.advance(on, -1.0);
    assert!((scene.time_of(back) - scene.time_of(end)).abs() < 1e-6);
}

/// Part-way along a segment is one more move made than the segment starts at,
/// in the operation the segment belongs to, and the cutter is on the segment.
#[test]
fn a_playhead_part_way_is_a_replay_position() {
    let (_, _, scene) = scene();
    for shown in [0, 5, scene.ops[1].first] {
        assert_eq!(
            scene.target(Playhead::at(shown)),
            (scene.position(shown), 0.0)
        );
        let (at, f) = scene.target(Playhead {
            shown,
            fraction: 0.5,
        });
        assert_eq!(f, 0.5);
        // Finishing that segment makes the move it is heading for.
        let done = scene.position(shown + 1);
        assert_eq!((at.op, at.moves + 1), (done.op, done.moves));
        let (op, tip) = scene
            .cutter_at(Playhead {
                shown,
                fraction: 0.5,
            })
            .unwrap();
        // Halfway along the move it shows: along its arc, for a helix.
        let s = &scene.segments[shown];
        assert_eq!(op, s.op as usize);
        assert!((tip - s.point_at(0.5)).length() < 1e-9);
        if s.kind == camcraft_core::path::toolpath::MoveKind::Linear {
            assert!((tip - (s.a + s.b) * 0.5).length() < 1e-9);
        }
    }
}

#[test]
fn the_playhead_names_the_move_it_stands_on() {
    let (_, _, scene) = scene();
    assert!(scene.at(0).is_none(), "nothing shown, nothing to name");
    let first = scene.at(1).unwrap();
    assert_eq!((first.op, first.op_name), (0, "rough"));
    assert_eq!(first.segment, &scene.segments[0]);

    let boundary = scene.ops[1].first;
    assert_eq!(scene.at(boundary).unwrap().op_name, "rough");
    assert_eq!(scene.at(boundary + 1).unwrap().op_name, "finish");
    let last = scene.at(scene.segments.len()).unwrap();
    assert_eq!(last.segment, scene.segments.last().unwrap());
    assert!(scene.at(scene.segments.len() + 1).is_none());
}

#[test]
fn a_box_is_twelve_edges_along_the_axes() {
    let (_, result, _) = scene();
    let edges = box_edges(&result.stocks[0]);
    assert_eq!(edges.len(), 12);
    for (a, b) in &edges {
        // Every edge runs along exactly one axis.
        let d = (*b - *a).abs();
        assert_eq!(
            [d.x > 0.0, d.y > 0.0, d.z > 0.0]
                .iter()
                .filter(|x| **x)
                .count(),
            1
        );
    }
    let top = edges
        .iter()
        .map(|(a, b)| a.z.max(b.z))
        .fold(f64::MIN, f64::max);
    assert_eq!(top, result.heights.stock_top);
}

fn tool(kind: ToolKind, diameter: f64, corner: f64) -> ToolSpec {
    ToolSpec {
        kind,
        diameter,
        corner,
        ..ToolSpec::default()
    }
}

/// The cutter's tip is the controlled point: it must sit at the origin, and the
/// cutter must be as wide as the tool.
#[test]
fn cutters_have_their_tip_at_the_origin_and_their_real_width() {
    for t in [
        tool(ToolKind::Flat, 6.0, 0.0),
        tool(ToolKind::Ball, 6.0, 0.0),
        tool(ToolKind::Bullnose, 6.0, 1.0),
        ToolSpec {
            angle: Some(90.0),
            tip_diameter: 1.0,
            ..tool(ToolKind::Cone, 6.0, 0.0)
        },
        tool(ToolKind::Drill, 6.0, 0.0),
        ToolSpec {
            pitch: Some(1.0),
            flute_length: Some(1.0),
            ..tool(ToolKind::ThreadMill, 6.0, 0.0)
        },
    ] {
        let mesh = cutter_mesh(&t, None);
        let points = || mesh.iter().flatten();
        let lowest = points().map(|p| p.z).fold(f32::MAX, f32::min);
        assert!(lowest.abs() < 1e-6, "{:?}: tip at {lowest}", t.kind);
        let widest = points().map(|p| p.truncate().length()).fold(0.0, f32::max);
        assert!((widest - 3.0).abs() < 1e-4, "{:?}: radius {widest}", t.kind);
        // Only the very tip sits on the axis at Z=0 for a ball; a flat's whole
        // bottom face is at Z=0.
        let on_floor = points()
            .filter(|p| p.z.abs() < 1e-6)
            .map(|p| p.truncate().length());
        let floor = on_floor.fold(0.0, f32::max);
        match t.kind {
            ToolKind::Flat => assert!((floor - 3.0).abs() < 1e-4),
            ToolKind::Ball => assert!(floor < 1e-4),
            ToolKind::Bullnose => assert!((floor - 2.0).abs() < 1e-4),
            ToolKind::Cone => assert!((floor - 0.5).abs() < 1e-4, "{floor}"),
            ToolKind::Drill => assert!(floor < 1e-4, "{floor}"),
            // Its tooth's root, a pitch's V of 60° in from its point.
            ToolKind::ThreadMill => {
                let root = 3.0 - 0.5 / 30f32.to_radians().tan();
                assert!((floor - root).abs() < 1e-4, "{floor}");
            }
        }
    }
}

#[test]
fn a_run_gives_each_operation_its_own_cutter() {
    let (_, _, scene) = scene();
    let width = |i: usize| {
        scene.ops[i]
            .cutter
            .iter()
            .flatten()
            .map(|p| p.truncate().length())
            .fold(0.0, f32::max)
    };
    assert!((width(0) - 2.0).abs() < 1e-4, "rough is a 4 mm flat");
    assert!((width(1) - 1.5).abs() < 1e-4, "finish is a 3 mm ball");
}
