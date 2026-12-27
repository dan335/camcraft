use std::path::Path;

use camcraft_engine::run::Kept;
use camcraft_job::StrategySpec;

use super::*;
use crate::test_support::{recheck, run_small, small_job};
use crate::{job_text, load_job_model, parse_job};

/// One operation generated alone, the other kept: the kept one is cut into
/// the material again, so the result is what generating both gives. One
/// skipped or turned off has no paths and cuts nothing, and only what runs
/// is checked, so a skipped operation may be unfinished.
#[test]
fn operations_are_kept_skipped_and_turned_off() {
    let mut job = small_job();
    let mut second = job.setups[0].operations[0].clone();
    second.name = "across".into();
    second.strategy = StrategySpec::Parallel { angle: 90.0 };
    job.setups[0].operations.push(second);
    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let models: Models<'_> = [("hinge", &model)].into_iter().collect();
    let final_heights = |ran: &Ran| {
        let last = ran.result.keyframes.last().unwrap().unpack().unwrap();
        last.top().data().to_vec()
    };

    let both = run_setup_coarsely(&job, 0, &models, &[]).unwrap();
    assert!(
        both.result
            .operations
            .iter()
            .all(|o| o.made == Made::Generated)
    );

    // Kept, cut again; and kept with the material it left, put back: the
    // same either way.
    for between in [None, both.result.between(0)] {
        let first = Box::new(Kept {
            result: both.result.operations[0].clone(),
            between,
        });
        let plans = [Plan::Keep(first), Plan::Generate];
        let kept = run_setup_coarsely(&job, 0, &models, &plans).unwrap();
        assert_eq!(kept.result.operations[0].made, Made::Kept);
        assert_eq!(kept.result.operations[1].made, Made::Generated);
        assert_eq!(
            kept.result.operations[1].path.moves(),
            both.result.operations[1].path.moves()
        );
        assert_eq!(kept.result.keyframes[1], both.result.keyframes[1]);
        assert_eq!(final_heights(&kept), final_heights(&both));
    }

    // The second's passes, linked again over the material the first leaves:
    // the same program, and the same material, as working them out again.
    let planned = both.result.operations[1].planned.clone().unwrap();
    let plans = [Plan::Generate, Plan::Relink(planned, None)];
    let relinked = run_setup_coarsely(&job, 0, &models, &plans).unwrap();
    assert_eq!(relinked.result.operations[1].made, Made::Relinked);
    assert_eq!(
        relinked.result.operations[1].path.moves(),
        both.result.operations[1].path.moves()
    );
    assert_eq!(final_heights(&relinked), final_heights(&both));

    // Skipped: nothing of it, and it need not be finished to run the other.
    job.setups[0].operations[0].tool = None;
    let plans = [Plan::Skip, Plan::Generate];
    let skipped = run_setup_coarsely(&job, 0, &models, &plans).unwrap();
    assert_eq!(skipped.result.operations[0].made, Made::Skipped);
    assert!(skipped.result.operations[0].path.is_empty());
    assert_eq!(skipped.result.operations[0].sim.removed_mm3, 0.0);
    assert!(skipped.checks.groups.iter().all(|g| g.op != Some(0)));
    assert!(
        run_setup_coarsely(&job, 0, &models, &[]).is_err(),
        "unfinished, it cannot run"
    );

    // Turned off: left out of any run, whatever the plan.
    job.setups[0].operations[0].enabled = false;
    let off = run_setup_coarsely(&job, 0, &models, &[]).unwrap();
    assert_eq!(off.result.operations[0].made, Made::Disabled);
    assert!(off.result.operations[0].path.is_empty());
    assert_eq!(off.result.operations[1].made, Made::Generated);
}

/// A real part, finished only on its highest flat face, with its work zero on
/// a corner of that face: it runs and verifies clean, every cut keeps the
/// tool's centre over the face, the corner is the setup's zero, and the job
/// is written and read back the same.
#[test]
fn a_real_part_kept_to_a_picked_face() {
    use camcraft_geom::topology::FaceKind;
    use camcraft_job::{FeatureRef, Origin, PointRef, Snap};
    use camcraft_toolpath::path::toolpath::MoveRole;
    let mut job = small_job();
    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let (mesh, t) = (model.mesh(), model.body.topology());
    let (face, _) = t
        .faces()
        .iter()
        .enumerate()
        .filter_map(|(i, f)| match f.kind {
            FaceKind::Plane { normal, offset } if normal.z > 0.99 && f.area > 20.0 => {
                Some((u32::try_from(i).ok()?, offset))
            }
            _ => None,
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    let f = t.face(face).unwrap();
    let tri = mesh.triangle(f.triangles[0] as usize).unwrap();
    let at = (tri[0] + tri[1] + tri[2]) / 3.0;
    job.setups[0].operations[0]
        .selection
        .faces
        .push(FeatureRef {
            model: "hinge".into(),
            index: face,
            at: at.to_array(),
        });
    job.setups[0].operations[0].boundary.kind = camcraft_job::Boundary::Selection;
    let corner = t
        .edge(f.edges[0])
        .and_then(|e| e.ends)
        .map(|[a, _]| a)
        .unwrap();
    let position = t.vertex(corner).unwrap().position;
    job.setups[0].origin = Origin::Point {
        point: PointRef {
            model: "hinge".into(),
            snap: Snap::Vertex,
            index: corner,
            at: position.to_array(),
        },
        offset: [0.0; 3],
    };
    job.validate().unwrap();

    let models: Models<'_> = [("hinge", &model)].into_iter().collect();
    let ran = run_setup(&job, 0, &models).unwrap();
    assert!(ran.result.is_clean(), "{:?}", ran.warnings);
    let frame = ran.result.places[0].frame;
    assert!(frame.to_setup(position).length() < 1e-9);

    // The face's extent in the setup, which every cut must keep over.
    let (lo, hi) = f
        .triangles
        .iter()
        .filter_map(|&i| mesh.triangle(i as usize))
        .flatten()
        .map(|p| frame.to_setup(p).truncate())
        .fold(
            (glam::DVec2::splat(f64::MAX), glam::DVec2::splat(f64::MIN)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        );
    let cuts: Vec<_> = ran.result.operations[0]
        .path
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Cut)
        .map(|m| m.to.truncate())
        .collect();
    assert!(cuts.len() > 10, "only {} cuts", cuts.len());
    for p in cuts {
        assert!(
            p.x >= lo.x - 0.03 && p.x <= hi.x + 0.03 && p.y >= lo.y - 0.03 && p.y <= hi.y + 0.03,
            "a cut at {p} leaves the face ({lo} to {hi})"
        );
    }

    let text = job_text(&job).unwrap();
    assert_eq!(parse_job(&text, "picked").unwrap(), job);
}

/// Three copies of a part, each moved, turned and scaled its own way, one
/// unevenly, finished on each one's highest flat face with the work zero on a
/// corner of the second: the picks, saved where the file has them, are found
/// on each placed copy; every face is cut over where it now is, the work zero
/// is the placed corner, and the run verifies clean against all three.
#[test]
fn several_placed_models_are_cut_where_they_are() {
    use camcraft_geom::topology::FaceKind;
    use camcraft_job::{
        Boundary, FeatureRef, LayoutPart, ModelDef, Origin, PointRef, Snap, Transform,
    };
    use camcraft_toolpath::path::toolpath::MoveRole;
    let mut job = small_job();
    let hinge = job.models[0].clone();
    let places = [
        ("a", [0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0; 3]),
        ("b", [90.0, 10.0, 3.0], [0.0, 0.0, 90.0], [0.8; 3]),
        ("c", [30.0, 90.0, -2.0], [0.0, 0.0, -45.0], [1.2, 1.0, 0.7]),
    ];
    job.models = places
        .iter()
        .map(|&(name, ..)| ModelDef {
            box_size: None,
            shape: None,
            body: None,
            name: name.into(),
            ..hinge.clone()
        })
        .collect();
    let layout = job.layouts[0].name.clone();
    job.layouts[0].parts = places
        .iter()
        .map(|&(name, position, rotation, scale)| LayoutPart {
            transform: Transform {
                position,
                rotation,
                scale,
            },
            ..LayoutPart::of(name)
        })
        .collect();
    let loaded = crate::load_models(&job, Path::new("."), &[0]).unwrap();
    // Each part as its layout places it: the first where its file has it.
    let parts: Vec<&crate::Model> = places
        .iter()
        .enumerate()
        .map(|(i, &(name, ..))| match name {
            "a" => &loaded.models[name],
            _ => &loaded.placed[&(layout.clone(), i)],
        })
        .collect();

    // The highest flat face up, from the file, the same on every copy.
    let file = &loaded.models["a"].file;
    let (mesh, t) = (file.mesh(), file.topology());
    let face = t
        .faces()
        .iter()
        .enumerate()
        .filter_map(|(i, f)| match f.kind {
            FaceKind::Plane { normal, offset } if normal.z > 0.99 && f.area > 20.0 => {
                Some((u32::try_from(i).ok()?, offset))
            }
            _ => None,
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap()
        .0;
    let f = t.face(face).unwrap();
    let tri = mesh.triangle(f.triangles[0] as usize).unwrap();
    let at = ((tri[0] + tri[1] + tri[2]) / 3.0).to_array();
    let op = &mut job.setups[0].operations[0];
    op.selection.faces = places
        .iter()
        .map(|p| FeatureRef {
            model: p.0.into(),
            index: face,
            at,
        })
        .collect();
    op.boundary.kind = Boundary::Selection;
    let corner = t
        .edge(f.edges[0])
        .and_then(|e| e.ends)
        .map(|[a, _]| a)
        .unwrap();
    job.setups[0].origin = Origin::Point {
        point: PointRef {
            model: "b".into(),
            snap: Snap::Vertex,
            index: corner,
            at: t.vertex(corner).unwrap().position.to_array(),
        },
        offset: [0.0; 3],
    };
    job.validate().unwrap();

    let models: Models<'_> = crate::models_of(&loaded);
    let ran = run_setup(&job, 0, &models).unwrap();
    assert!(ran.result.is_clean(), "{:?}", ran.warnings);
    let frame = ran.result.places[0].frame;
    // Corners are numbered by where they are, so the turned copy's differ:
    // the pick is found by its point.
    let placed_corner = parts[1]
        .body
        .placement()
        .transform_point3(t.vertex(corner).unwrap().position);
    assert!(frame.to_setup(placed_corner).length() < 1e-9);

    let cuts: Vec<_> = ran.result.operations[0]
        .path
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Cut)
        .map(|m| m.to.truncate())
        .collect();
    for (model, (name, ..)) in parts.iter().zip(&places) {
        // The placed face's extent in the setup.
        let body = &model.body;
        let placed = body.topology().face(face).unwrap();
        let (lo, hi) = placed
            .triangles
            .iter()
            .filter_map(|&i| body.mesh().triangle(i as usize))
            .flatten()
            .map(|p| frame.to_setup(p).truncate())
            .fold(
                (glam::DVec2::splat(f64::MAX), glam::DVec2::splat(f64::MIN)),
                |(lo, hi), p| (lo.min(p), hi.max(p)),
            );
        let over = cuts
            .iter()
            .filter(|p| p.x >= lo.x && p.x <= hi.x && p.y >= lo.y && p.y <= hi.y)
            .count();
        assert!(over > 10, "'{name}': only {over} cuts over its face");
    }
    let text = job_text(&job).unwrap();
    assert_eq!(parse_job(&text, "placed").unwrap(), job);
}

/// The gate is the one policy both front ends share: a clean job passes, and
/// an unclean one passes only when forced.
#[test]
fn the_gate_refuses_an_unverified_job_unless_forced() {
    let mut ran = run_small();
    assert_eq!(gate(&ran, false).unwrap(), Passed::Verified);

    // Make it unclean the way the simulator would: a rapid through material.
    let op = ran.result.operations.first_mut().unwrap();
    op.sim.rapid_contacts = 1;
    assert!(matches!(gate(&ran, false), Err(SessionError::Refused)));
    assert_eq!(gate(&ran, true).unwrap(), Passed::Forced);
}

/// The gate is "no failures": a path the engine is happy with, but the checks
/// are not, is refused.
#[test]
fn a_failed_check_closes_the_gate() {
    use camcraft_toolpath::path::toolpath::MoveRole;
    use glam::dvec3;
    let mut ran = run_small();
    assert!(ran.result.is_clean());
    ran.checks = recheck(&ran, |p| {
        let at = p.moves().last().unwrap().to;
        p.feed_to(at + dvec3(3.0, 0.0, -1.0), MoveRole::Plunge, 300.0)
            .unwrap();
    });
    assert!(matches!(gate(&ran, false), Err(SessionError::Refused)));
    assert_eq!(gate(&ran, true).unwrap(), Passed::Forced);
}

/// Watched, a run tells what it has made each time it makes an operation:
/// one more each time, the material after each, never finished and never
/// passing; and the result at the end is finished.
#[test]
fn a_watched_run_tells_what_it_has_made_so_far() {
    let mut job = small_job();
    let mut second = job.setups[0].operations[0].clone();
    second.name = "across".into();
    second.strategy = StrategySpec::Parallel { angle: 90.0 };
    job.setups[0].operations.push(second);
    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let models: Models<'_> = [("hinge", &model)].into_iter().collect();
    let control = Control::new(2);
    let mut so_far = Vec::new();
    let ran = run_setup_watched(
        &job,
        0,
        job.first_machine(0),
        &models,
        &[],
        LaidOut::Nothing,
        &control,
        &Threads::all().unwrap(),
        &mut |u| {
            if let Underway::SoFar(ran) = u {
                so_far.push(ran);
            }
        },
    )
    .unwrap();
    assert_eq!(so_far.len(), 2);
    for (k, partial) in so_far.iter().enumerate() {
        assert_eq!(partial.result.operations.len(), k + 1);
        assert_eq!(partial.result.keyframes.len(), k + 2);
        assert!(!partial.finished && !partial.passed());
    }
    assert!(ran.finished);
    assert_eq!(
        so_far[1].result.operations[1].path,
        ran.result.operations[1].path
    );
}

/// Stopped from its second operation, a watched run has told its first, and
/// ends stopped.
#[test]
fn a_watched_run_stopped_ends_stopped_with_what_it_made_told() {
    let mut job = small_job();
    let mut second = job.setups[0].operations[0].clone();
    second.name = "across".into();
    job.setups[0].operations.push(second);
    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let models: Models<'_> = [("hinge", &model)].into_iter().collect();
    let control = Control::new(2);
    control.stop_from(1);
    let mut told = 0;
    let err = run_setup_watched(
        &job,
        0,
        job.first_machine(0),
        &models,
        &[],
        LaidOut::Nothing,
        &control,
        &Threads::all().unwrap(),
        &mut |u| {
            if let Underway::SoFar(ran) = u {
                told = ran.result.operations.len();
            }
        },
    )
    .unwrap_err();
    assert!(err.is_stopped(), "{err}");
    assert_eq!(told, 1);
}

/// A job on the part made for the basic operations (`ops_block.step`), its
/// stock 5 mm round it and 2 mm over, with a 6 mm flat end mill, `flat6`,
/// and `tools`, and a setup called each of `setups`, none with operations
/// yet.
fn on_ops_block(tools: &str, setups: &[&str]) -> Job {
    let model = crate::test_support::fixture("ops_block.step")
        .display()
        .to_string()
        .replace('\\', "/");
    let setups: String = setups
        .iter()
        .map(|name| {
            format!(
                "\n[[setup]]\nname = \"{name}\"\nmodels = [\"part\"]\nstocks = [\"block\"]\npost = \"masso\"\n"
            )
        })
        .collect();
    let text = format!(
        r#"
version = 1
tolerance = 0.01

[tools.flat6]
kind = "flat"
diameter = 6.0
rpm = 18000
flutes = 3
flute_length = 20.0
shoulder_length = 20.0
shank_diameter = 6.0
overall_length = 63.0
stickout = 22.5
{tools}
[[model]]
name = "part"
path = "{model}"

[[stock]]
name = "block"
kind = "around-models"
margin = [5.0, 5.0, 2.0]
{setups}"#
    );
    parse_job(&text, "ops_block").unwrap()
}

/// A new operation called `name` of `strategy` with `job`'s `tool`, as the
/// app makes one, cutting at 1500 mm/min.
fn fresh(job: &Job, name: &str, strategy: &str, tool: &str) -> camcraft_job::Operation {
    let mut op = camcraft_job::Operation::fresh(
        name,
        StrategySpec::named(strategy).unwrap(),
        (Some(tool.to_string()), job.tools.get(tool), None),
    );
    op.passes.feed = 1500.0;
    op
}

/// `job` read back, so its expressions are worked out as a job read from disk
/// has them, and checked.
fn read_back(job: &Job) -> Job {
    let job = parse_job(&job_text(job).unwrap(), "ops_block").unwrap();
    job.validate().unwrap();
    job
}

/// A pick on the part at `at`.
fn on_part(at: [f64; 3]) -> camcraft_job::FeatureRef {
    camcraft_job::FeatureRef {
        model: "part".into(),
        index: 0,
        at,
    }
}

/// The edges round the rectangular pocket at height `z`, its floor at 14 mm or
/// its rim at 20, by a point on each: it runs from -40 to 0 in X and -18 to 18
/// in Y, its corners 6 mm round.
fn pocket_edges(z: f64) -> Vec<camcraft_job::FeatureRef> {
    let s = 6.0 * std::f64::consts::FRAC_1_SQRT_2;
    [
        [-20.0, 18.0],
        [0.0, 0.0],
        [-20.0, -18.0],
        [-40.0, 0.0],
        [-34.0 - s, 12.0 + s],
        [-6.0 + s, 12.0 + s],
        [-34.0 - s, -12.0 - s],
        [-6.0 + s, -12.0 - s],
    ]
    .into_iter()
    .map(|[x, y]| on_part([x, y, z]))
    .collect()
}

/// How many arcs `op`'s program has, written for `setup` of `job`.
fn arcs_in(job: &Job, setup: usize, op: &camcraft_engine::run::OperationResult) -> (usize, String) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let (profile, wcs) = crate::setup_post(job, setup, job.first_machine(setup), dir).unwrap();
    let (program, _) = crate::program(
        &crate::posting::post::tests::alone(op),
        wcs,
        &camcraft_post::work_zero::WorkZero::default(),
        &profile,
        &op.name,
    )
    .unwrap();
    let arcs = program
        .lines()
        .filter(|l| l.contains("G2") || l.contains("G3"))
        .count();
    (arcs, program)
}

/// A Bore and a Circular, each a new operation as the app makes one, cut the
/// part made for the basic operations (`ops_block.step`): its
/// round pocket, 24 mm across and 8 deep, with a 6 mm flat end mill in
/// multiple passes, and its two blind holes, 6 mm across, with a 4 mm one,
/// after the stock's top is faced. Every check passes, every program reads
/// back with its circles as arcs, and the material each leaves is the hole it
/// was picked by, to the job's tolerance.
#[test]
fn bore_and_circular_cut_the_holes_they_are_picked_by() {
    use crate::{load_models, models_of};

    let flat4 = r#"
[tools.flat4]
kind = "flat"
diameter = 4.0
rpm = 18000
flutes = 2
flute_length = 14.0
shoulder_length = 16.0
shank_diameter = 4.0
overall_length = 50.0
stickout = 20.0
"#;
    let mut job = on_ops_block(flat4, &["bore", "circular"]);
    for (i, strategy) in ["bore", "circular"].into_iter().enumerate() {
        let face = fresh(&job, "face", "face", "flat6");
        let mut pocket = fresh(&job, "pocket", strategy, "flat6");
        pocket.selection.faces = vec![on_part([37.0, 10.0, 16.0])];
        // Multiple passes, three, half the tool apart: in to its middle.
        if let StrategySpec::Bore {
            multiple_passes,
            stepovers,
            ..
        }
        | StrategySpec::Circular {
            multiple_passes,
            stepovers,
            ..
        } = &mut pocket.strategy
        {
            *multiple_passes = true;
            *stepovers = 3;
        }
        let mut holes = fresh(&job, "holes", strategy, "flat4");
        holes.selection.faces = vec![on_part([18.0, -22.0, 14.0]), on_part([38.0, -22.0, 14.0])];
        job.setups[i].operations = vec![face, pocket, holes];
    }
    let job = read_back(&job);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let loaded = load_models(&job, dir, &[0, 1]).unwrap();
    // The round pocket, and the holes, each a centre, radius and floor.
    let walls = [
        (1, vec![([25.0, 10.0], 12.0, 12.0)]),
        (
            2,
            vec![([15.0, -22.0], 3.0, 8.0), ([35.0, -22.0], 3.0, 8.0)],
        ),
    ];
    for (i, strategy) in ["bore", "circular"].into_iter().enumerate() {
        let ran = run_setup(&job, i, &models_of(&loaded)).unwrap();
        assert!(
            ran.checks.failures().count() == 0,
            "{strategy}: {:?}",
            ran.checks
        );
        assert_eq!(ran.result.verify.gouged, 0, "{strategy}");
        for (index, holes) in &walls {
            let op = &ran.result.operations[*index];
            assert_eq!(op.strategy, strategy);
            assert_eq!(op.sim.rapid_contacts, 0, "{strategy}/{}", op.name);
            assert!(
                op.warnings.is_empty(),
                "{strategy}/{}: {:?}",
                op.name,
                op.warnings
            );
            let (arcs, program) = arcs_in(&job, i, op);
            assert!(arcs > 10, "{strategy}/{}: {arcs} arcs\n{program}", op.name);
            // Nothing is left in the hole, above its floor, but where the grid
            // meets its wall.
            let stock = ran.result.keyframes[index + 1].unpack().unwrap();
            let field = stock.top();
            let part = &ran.result.part;
            for &(centre, radius, floor) in holes {
                let centre = glam::DVec2::from_array(centre);
                let mut inside = 0;
                for iy in 0..field.ny() {
                    for ix in 0..field.nx() {
                        let p = field.position(ix, iy).unwrap();
                        if p.distance(centre) > radius - 2.0 * field.pitch() {
                            continue;
                        }
                        inside += 1;
                        let left = field.get(ix, iy).unwrap();
                        let under = part.height_at(p.x, p.y).unwrap();
                        assert!(
                            (under - floor).abs() < 1e-3,
                            "{strategy}: the part at {p} is at {under}"
                        );
                        assert!(
                            left - under <= job.tolerance,
                            "{strategy}/{}: {:.4} left at {p}",
                            op.name,
                            left - under
                        );
                    }
                }
                assert!(inside > 100, "{strategy}: {inside} cells in the hole");
            }
        }
    }
}

/// A Trace and a Slot, each a new operation as the app makes one, on the part
/// made for the basic operations (`ops_block.step`). The trace
/// follows the edges round its pocket's floor, 8 mm down, a 6 mm flat end mill
/// kept to their left, inside: every check passes, its program has the
/// pocket's round corners as arcs, and it cuts the band beside the pocket's
/// wall down to its floor. The block has no slot: a slot picked by the same
/// edges is refused, as the loop of a pocket, not a slot.
#[test]
fn trace_follows_a_pocket_floor_and_slot_refuses_it() {
    use camcraft_job::Compensation;

    use crate::{load_models, models_of};

    let mut job = on_ops_block("", &["trace"]);
    let edges = pocket_edges(14.0);
    let mut trace = fresh(&job, "trace", "trace", "flat6");
    trace.selection.edges.clone_from(&edges);
    if let StrategySpec::Trace { compensation, .. } = &mut trace.strategy {
        *compensation = Compensation::Left;
    }
    job.setups[0].operations = vec![trace];
    let job = read_back(&job);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let loaded = load_models(&job, dir, &[0]).unwrap();
    let ran = run_setup(&job, 0, &models_of(&loaded)).unwrap();
    assert!(ran.checks.failures().count() == 0, "{:?}", ran.checks);
    assert_eq!(ran.result.verify.gouged, 0);
    let op = &ran.result.operations[0];
    assert_eq!(op.strategy, "trace");
    assert_eq!(op.sim.rapid_contacts, 0);
    assert!(op.warnings.is_empty(), "{:?}", op.warnings);
    let (arcs, program) = arcs_in(&job, 0, op);
    assert!(arcs >= 4, "{arcs} arcs\n{program}");
    // How far inside the pocket's wall a point is, seen from above.
    let inside = |p: glam::DVec2| {
        let q = (p - glam::dvec2(-20.0, 0.0)).abs() - glam::dvec2(20.0 - 6.0, 18.0 - 6.0);
        let d = q.max(glam::DVec2::ZERO).length() + q.x.max(q.y).min(0.0) - 6.0;
        -d
    };
    let stock = ran.result.keyframes[1].unpack().unwrap();
    let field = stock.top();
    let edge = 2.0 * field.pitch();
    let mut band = 0;
    for iy in 0..field.ny() {
        for ix in 0..field.nx() {
            let p = field.position(ix, iy).unwrap();
            let d = inside(p);
            if d > edge && d < 6.0 - edge {
                band += 1;
                let left = field.get(ix, iy).unwrap();
                assert!(left <= 14.0 + job.tolerance, "{left:.4} left at {p}");
            }
        }
    }
    assert!(band > 100, "{band} cells in the band");

    // The same edges picked for a slot: a pocket's floor, not a slot's.
    let mut slotted = job.clone();
    let mut slot = fresh(&job, "slot", "slot", "flat6");
    slot.selection.edges = edges;
    slotted.setups[0].operations = vec![slot];
    let err = run_setup(&slotted, 0, &models_of(&loaded)).unwrap_err();
    assert!(err.to_string().contains("is not a slot"), "{err}");
}

/// A 2D Adaptive and a 2D Chamfer, each a new operation as the app makes one,
/// on the part made for the basic operations
/// (`ops_block.step`), after a face takes the stock down to its top: 2D
/// adaptive clears the rectangular pocket, picked by its floor, to size; a
/// 90° V-bit chamfers its rim 1 mm wide. Every check passes, nothing is a
/// gouge, the pocket is cleared to its floor, and the stock along the rim is
/// the chamfer asked, to the job's tolerance.
#[test]
fn adaptive_2d_clears_a_pocket_and_chamfer_2d_breaks_its_rim() {
    use camcraft_job::StockToLeave;

    use crate::{load_models, models_of};

    let v90 = r#"
[tools.v90]
kind = "cone"
angle = 90.0
diameter = 6.35
rpm = 18000
flute_length = 4.0
shank_diameter = 6.35
overall_length = 50.0
stickout = 20.0
"#;
    let mut job = on_ops_block(v90, &["pocket"]);
    let face = fresh(&job, "face", "face", "flat6");
    let mut adaptive = fresh(&job, "adaptive", "adaptive-2d", "flat6");
    adaptive.outline = camcraft_job::Outline::Selection;
    adaptive.passes.stock_to_leave = StockToLeave::default();
    adaptive.selection.faces.push(on_part([-20.0, 0.0, 14.0]));
    let mut chamfer = fresh(&job, "chamfer", "chamfer-2d", "v90");
    // The pocket's rim at the top, 20 mm up.
    chamfer.selection.edges = pocket_edges(20.0);
    if let StrategySpec::Chamfer2d { width, .. } = &mut chamfer.strategy {
        *width = 1.0;
    }
    job.setups[0].operations = vec![face, adaptive, chamfer];
    let job = read_back(&job);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let loaded = load_models(&job, dir, &[0]).unwrap();
    let ran = run_setup(&job, 0, &models_of(&loaded)).unwrap();
    assert!(ran.checks.failures().count() == 0, "{:?}", ran.checks);
    assert_eq!(ran.result.verify.gouged, 0);
    for op in &ran.result.operations {
        assert_eq!(op.sim.rapid_contacts, 0, "{}", op.name);
    }
    let adaptive = &ran.result.operations[1];
    assert_eq!(adaptive.strategy, "adaptive-2d");
    let chamfer = &ran.result.operations[2];
    assert_eq!(chamfer.strategy, "chamfer-2d");
    assert!(chamfer.warnings.is_empty(), "{:?}", chamfer.warnings);
    let stock = ran.result.keyframes.last().unwrap().unpack().unwrap();
    let field = stock.top();
    let pitch = field.pitch();
    let allowed = job.tolerance + 2.0 * pitch;
    let (mut floor, mut rim) = (0, 0);
    for iy in 0..field.ny() {
        for ix in 0..field.nx() {
            let p = field.position(ix, iy).unwrap();
            let h = field.get(ix, iy).unwrap();
            // The pocket's floor, away from its walls.
            if p.x > -34.0 && p.x < -6.0 && p.y.abs() < 12.0 {
                floor += 1;
                assert!(h <= 14.0 + job.tolerance, "{h:.4} left at {p}");
            }
            // Beside its long sides, outside it, within the chamfer.
            let d = p.y.abs() - 18.0;
            if p.x > -32.0 && p.x < -8.0 && d > pitch && d < 1.0 - pitch {
                rim += 1;
                let meant = 19.0 + d;
                assert!(
                    (h - meant).abs() <= allowed,
                    "{h:.4} at {p}, meant {meant:.4}"
                );
            }
        }
    }
    assert!(
        floor > 100 && rim > 100,
        "{floor} on the floor, {rim} on the rim"
    );
}

/// The run's report gains each operation's time on its machine and the
/// setup's where the machine says how it moves, and is as it was where it
/// does not ([decision 0053]).
///
/// [decision 0053]: ../../../../../docs/decisions/0053-how-a-machine-moves.md
#[test]
fn the_summary_says_the_times_only_where_the_machine_moves() {
    use camcraft_job::Motion;
    use camcraft_toolpath::path::motion::plan;
    let ran = run_small();
    let ops = &ran.result.operations;
    let plain = summary(
        &ran.result,
        &Worked::all(ops, &[], None, &crate::checks::chips::Stock::default()),
        &[],
        (None, None),
    );
    assert!(ran.notes.ends_with(&plain), "{:?}", ran.notes);
    let motion = Motion {
        top_speed: [15000.0, 15000.0, 7500.0],
        acceleration: [500.0; 3],
        junction_deviation: 0.01,
    };
    let timed = summary(
        &ran.result,
        &Worked::all(
            ops,
            &[],
            Some(&motion),
            &crate::checks::chips::Stock::default(),
        ),
        &[],
        (Some("router"), None),
    );
    assert_eq!(timed.len(), plain.len() + 1);
    let planned = plan(&ops[0].path, &motion);
    assert_eq!(
        timed[0],
        format!("{}{}", plain[0], timing::operation_time("router", &planned))
    );
    // Its chips' line after it: the small job's tool says nothing of its
    // flutes, so the same either way.
    assert_eq!(
        plain[1],
        "finish: no chips worked out: its tool does not say how many flutes it has"
    );
    assert_eq!(timed[1], plain[1]);
    assert_eq!(timed[2], timing::setup_time("router", &[planned]));
    assert_eq!(timed[3..], plain[2..]);
}

/// A board the job describes, with no file, is faced as one read from a file
/// is: it stands where its transform puts it with its six sides as faces, and
/// the material over it comes off down to its top with nothing gouged.
#[test]
fn a_box_made_in_the_job_is_faced_like_a_model_from_a_file() {
    use crate::{load_models, models_of};

    let text = r#"
version = 1
tolerance = 0.05

[tools.flat6]
kind = "flat"
diameter = 6.0
rpm = 18000
flutes = 3
flute_length = 20.0
shoulder_length = 20.0
shank_diameter = 6.0
overall_length = 63.0
stickout = 22.5

[[model]]
name = "board"
box = [120.0, 80.0, 18.0]
transform = { position = [10.0, 5.0, 0.0] }

[[stock]]
name = "blank"
kind = "around-models"
margin = [0.0, 0.0, 2.0]

[[setup]]
name = "top"
models = ["board"]
stocks = ["blank"]
post = "masso"
"#;
    let mut job = parse_job(text, "board").unwrap();
    job.setups[0].operations = vec![fresh(&job, "face", "face", "flat6")];
    let job = read_back(&job);
    let loaded = load_models(&job, Path::new("."), &[0]).unwrap();
    let at = job
        .layout("blank")
        .unwrap()
        .parts_of("board")
        .next()
        .unwrap()
        .0;
    let board = &loaded.placed[&("blank".to_string(), at)];
    assert_eq!(board.body.topology().faces().len(), 6);
    let (lo, hi) = board
        .mesh()
        .vertices()
        .iter()
        .fold((glam::DVec3::MAX, glam::DVec3::MIN), |(lo, hi), v| {
            (lo.min(*v), hi.max(*v))
        });
    assert_eq!(lo, glam::dvec3(10.0, 5.0, 0.0));
    assert_eq!(hi, glam::dvec3(130.0, 85.0, 18.0));

    let ran = run_setup(&job, 0, &models_of(&loaded)).unwrap();
    assert!(ran.checks.failures().count() == 0, "{:?}", ran.checks);
    assert_eq!(ran.result.verify.gouged, 0);
    let stock = ran.result.keyframes.last().unwrap().unpack().unwrap();
    let field = stock.top();
    let pitch = field.pitch();
    let mut over = 0;
    for iy in 0..field.ny() {
        for ix in 0..field.nx() {
            let p = field.position(ix, iy).unwrap();
            let inside = p.x > 10.0 + pitch
                && p.x < 130.0 - pitch
                && p.y > 5.0 + pitch
                && p.y < 85.0 - pitch;
            if inside {
                over += 1;
                let h = field.get(ix, iy).unwrap();
                assert!((h - 18.0).abs() <= job.tolerance, "{h:.4} left at {p}");
            }
        }
    }
    assert!(over > 1000, "{over} cells over the board");
}

/// A program read for what its fixtures may change: its lines without their
/// line numbers, split where it cuts, from the first line at a feed to the
/// last, from the lines before and after; and of those, the rapids straight
/// up or down, each by its Z, apart from the rest.
struct Read {
    /// Before the first cut and after the last, but for the rapids straight
    /// up or down.
    around: Vec<String>,
    /// From the first line at a feed to the last.
    cutting: Vec<String>,
    /// The heights of the rapids straight up or down, before the first cut
    /// and after the last.
    heights: Vec<f64>,
}

impl Read {
    fn of(text: &str) -> Self {
        let lines: Vec<Vec<&str>> = text
            .lines()
            .map(|l| {
                l.split_whitespace()
                    .filter(|w| !w.starts_with('N'))
                    .collect()
            })
            .collect();
        // The motion each line is in, the last G0 to G3 said on it or before.
        let mut modal = None;
        let feeding: Vec<bool> = lines
            .iter()
            .map(|words| {
                for w in words {
                    match *w {
                        "G0" | "G00" => modal = Some(0),
                        "G1" | "G01" | "G2" | "G02" | "G3" | "G03" => modal = Some(1),
                        _ => {}
                    }
                }
                modal == Some(1)
            })
            .collect();
        let first = feeding.iter().position(|&f| f).unwrap();
        let last = feeding.iter().rposition(|&f| f).unwrap();
        let mut read = Self {
            around: Vec::new(),
            cutting: Vec::new(),
            heights: Vec::new(),
        };
        for (i, words) in lines.iter().enumerate() {
            if (first..=last).contains(&i) {
                read.cutting.push(words.join(" "));
                continue;
            }
            let moved: Vec<&&str> = words.iter().filter(|w| **w != "G0").collect();
            match moved[..] {
                [z] if z.starts_with('Z') => read.heights.push(z[1..].parse().unwrap()),
                _ => read.around.push(words.join(" ")),
            }
        }
        read
    }
}

/// A job with fixtures, a clamp, a screw and a jig made in the job, each
/// standing clear of every move, runs, places them, passes its checks, and
/// posts what the same job without them posts, but for the heights it comes
/// and goes at: before its first cut and after its last, a rapid straight up
/// or down is raised, or added, to the height every fixture's top and
/// clearance asks, and nothing else is changed, its cuts and every other
/// line the same (decision 0080). With the clamp stood where the facing
/// passes go, the facing leaves out what of its passes would come within
/// its clearance: CC117 passes, CC249 says what the clamp made it leave,
/// and the setup is posted.
#[test]
fn fixtures_clear_of_the_moves_change_only_where_it_comes_and_goes() {
    use crate::{load_models, models_of};

    let text = |clamp_offset: f64| {
        format!(
            r#"
version = 2
tolerance = 0.05

[tools.flat6]
kind = "flat"
diameter = 6.0
rpm = 18000
flutes = 3
flute_length = 20.0
shoulder_length = 20.0
shank_diameter = 6.0
overall_length = 63.0
stickout = 22.5

[[model]]
name = "board"
box = [120.0, 80.0, 18.0]

[[model]]
name = "jig"
box = [20.0, 80.0, 30.0]
transform = {{ position = [-110.0, 0.0, -5.0] }}

[[stock]]
name = "blank"
kind = "around-models"
margin = [0.0, 0.0, 2.0]

[[setup]]
name = "top"
models = ["board"]
stocks = ["blank"]

[[setup.fixture]]
name = "clamp"
shape = "box"
size = [40.0, 25.0]
angle = 15.0
x = {{ from = "min", offset = {clamp_offset} }}
y = {{ from = "center" }}
top = {{ ref = "stock-top", offset = 15.0 }}

[[setup.fixture]]
name = "screw"
shape = "cylinder"
diameter = 10.0
x = {{ from = "max", offset = 30.0 }}
y = {{ from = "at", coordinate = 40.0 }}
top = {{ offset = 6.0 }}

[[setup.fixture]]
name = "jig"
shape = "model"
model = "jig"
"#
        )
    };
    let job = |clamp_offset: f64| {
        let mut job = parse_job(&text(clamp_offset), "clamped").unwrap();
        job.setups[0].operations = vec![fresh(&job, "face", "face", "flat6")];
        let job = read_back(&job);
        job.validate().unwrap();
        job
    };
    let dir = std::env::temp_dir().join(format!("camcraft-fixtures-{}", std::process::id()));
    let posted = |job: &Job| {
        let loaded = load_models(job, Path::new("."), &[0]).unwrap();
        let ran = run_setup(job, 0, &models_of(&loaded)).unwrap();
        let posting = crate::test_support::plan_one(job, &ran, &dir).unwrap();
        (ran, posting)
    };

    // Clear of every move: the clamp's middle 50 mm off the stock's left
    // side, the screw 30 mm off its right, the jig 30 mm beyond the clamp.
    let with = job(50.0);
    let mut without = with.clone();
    without.setups[0].fixtures.clear();
    let (ran, with_posting) = posted(&with);
    assert_eq!(ran.prepared.fixtures.len(), 3);
    let failed: Vec<_> = ran.checks.failures().collect();
    assert!(failed.is_empty(), "{failed:?}");
    assert!(with_posting.refused.is_empty());
    let (_, without_posting) = posted(&without);
    assert_eq!(with_posting.programs.len(), 1);
    assert_eq!(without_posting.programs.len(), 1);
    let (with_program, without_program) = (&with_posting.programs[0], &without_posting.programs[0]);
    let (a, b) = (
        Read::of(&with_program.text),
        Read::of(&without_program.text),
    );
    assert!(a.cutting.len() > 40, "{}", with_program.text);
    assert_eq!(a.cutting, b.cutting, "the same cuts");
    assert_eq!(
        a.around, b.around,
        "the same moves across, and the same end"
    );
    // It comes down from, and goes back up to, the clamp's top, 15 mm over
    // the stock's at Z20, and its clearance of 5 mm over that: higher than
    // the operation's clearance height, which it still goes down through.
    let top = |r: &Read| r.heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert_eq!(
        (top(&a), top(&b)),
        (40.0, 35.0),
        "{:?} for {:?}",
        a.heights,
        b.heights
    );
    assert!(
        b.heights.iter().all(|z| a.heights.contains(z)),
        "{:?} for {:?}",
        a.heights,
        b.heights
    );
    assert!(
        a.heights
            .iter()
            .all(|z| b.heights.contains(z) || *z == 40.0),
        "{:?} for {:?}",
        a.heights,
        b.heights
    );

    // The clamp's middle 5 mm off the side, where the passes go: the
    // facing is cut short of it, CC117 passes, CC249 names the clamp, and
    // the setup is posted.
    let (ran, in_the_way) = posted(&job(5.0));
    let failed: Vec<_> = ran.checks.failures().collect();
    assert!(failed.is_empty(), "{failed:?}");
    let found = |code: &str| {
        ran.checks
            .groups
            .iter()
            .flat_map(|g| &g.findings)
            .find(|f| f.code == code)
            .cloned()
    };
    assert_eq!(found("CC117").map(|f| f.level), Some(checks::Level::Pass));
    let left = found("CC249").unwrap();
    assert!(left.message.contains("'clamp'"), "{}", left.message);
    assert!(in_the_way.refused.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The rail jig cut on two machines, one with a wide spindle nose and one
/// that says nothing of its nose, its roughing tool held short so the nose
/// meets the block: how long generating the setup for both takes, every
/// operation worked out for each machine, as before, and the second taking
/// from the first what the machine cannot change; first with no trimming,
/// then with the finish trimmed, as the example has it. Each machine's
/// checks are its own: the nose fails CC108 and the bare machine does not.
/// `cargo test --release -p camcraft-session --lib runs::run::tests::two_machines_timed -- --ignored --nocapture`
#[test]
#[ignore = "times the rail jig on two machines: a minute or more, in a release build"]
fn two_machines_timed() {
    use std::time::Instant;

    use camcraft_job::{HolderMode, HolderSegment, Machine};
    use camcraft_toolpath::threads::Threads;

    use crate::runs::store::SetupStore;

    use crate::files::fs::job_dir;
    use crate::{load_models, models_of, read_job};

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rail-jig.camcraft");
    let mut job = read_job(&path).unwrap();
    job.machines.insert("bare".into(), Machine::default());
    job.machines.insert(
        "nose".into(),
        Machine {
            spindle: "ER20".into(),
            nose: vec![HolderSegment::cylinder(40.0, 30.0)],
            ..Machine::default()
        },
    );
    let rough = job.tools.get_mut("rough-6-flat").unwrap();
    rough.flute_length = Some(8.0);
    rough.stickout = Some(10.0);
    job.outputs[0].machine = "bare".into();
    let mut other = job.outputs[0].clone();
    other.name = "other".into();
    other.machine = "nose".into();
    job.outputs.push(other);
    let loaded = load_models(&job, &job_dir(&path), &[0]).unwrap();
    let models = models_of(&loaded);
    let threads = Threads::all().unwrap();
    let run = |job: &camcraft_job::Job, machine: &str, plans: &[Plan]| {
        let control = Control::new(job.setups[0].operations.len());
        control.read_chips();
        let start = Instant::now();
        let ran = run_setup_watched(
            job,
            0,
            Some(machine),
            &models,
            plans,
            LaidOut::Nothing,
            &control,
            &threads,
            &mut |_| {},
        )
        .unwrap();
        (ran, start.elapsed().as_secs_f64())
    };
    // The roughing's: the finish's shank meets the walls on either machine,
    // untrimmed.
    let cc108 = |ran: &Ran| {
        ran.checks
            .failures()
            .any(|(g, f)| g.op == Some(0) && f.code == "CC108")
    };
    for trimmed in [false, true] {
        let mut job = job.clone();
        if !trimmed {
            job.setups[0].operations[1].passes.holder.mode = HolderMode::Off;
        }
        let (bare, first) = run(&job, "bare", &[]);
        let (fresh, afresh) = run(&job, "nose", &[]);
        let mut store = SetupStore::new(Arc::default());
        store.keep(&Arc::new(bare.keys.clone()), &bare.result);
        let now =
            |m: Option<&str>| crate::runs::stage::keys(&job, 0, m, &models, &[]).map(Arc::new);
        let count = job.setups[0].operations.len();
        let plans = store.plans(count, Some("nose"), None, &now);
        let (shared, sharing) = run(&job, "nose", &plans);
        let made: Vec<_> = shared.result.operations.iter().map(|o| o.made).collect();
        // What any run costs that makes nothing: the bare machine's again,
        // every operation kept, laid out, verified, checked and read.
        let (_, rest) = run(&job, "bare", &store.plans(count, Some("bare"), None, &now));
        println!(
            "finish trimmed: {trimmed}; bare {first:.2} s; nose afresh {afresh:.2} s; \
             nose taking from bare {sharing:.2} s ({made:?}); bare again, all kept, \
             {rest:.2} s; both before {:.2} s, now {:.2} s",
            first + afresh,
            first + sharing
        );
        for (s, f) in shared
            .result
            .operations
            .iter()
            .zip(&fresh.result.operations)
        {
            assert_eq!(s.path, f.path, "{}", f.name);
            assert_eq!(s.contacts, f.contacts, "{}", f.name);
        }
        assert!(
            !cc108(&bare),
            "the bare machine has no nose to meet the block"
        );
        assert!(cc108(&shared) && cc108(&fresh), "the wide nose meets it");
    }
}

/// [`small_job`] with a second setup, `bottom`, the block turned over, that
/// starts from what the first, `finish`, left. Its block is the model's box,
/// the same block turned either way. The ball's flutes are longer than the
/// hinge is tall, so that its shank meets nothing either way up: with the
/// lengths assumed, it meets the underside's deep walls (CC108).
fn two_sided() -> Job {
    use camcraft_job::orientation::{Axis, Orientation};
    let mut job = small_job();
    for tool in job.tools.values_mut() {
        tool.flute_length = Some(40.0);
        tool.stickout = Some(50.0);
    }
    let mut bottom = job.setups[0].clone();
    bottom.name = "bottom".into();
    bottom.starts_from = Some("finish".into());
    bottom.places[0].orientation = Orientation {
        z: Axis::NegZ,
        x: Axis::PosX,
    };
    job.setups.push(bottom);
    job.validate().unwrap();
    job
}

/// `job`'s setups `wanted` run in the order they must run, each for the
/// machines its NC programs name, or for none, with the names of the setups
/// as they ran. [`small_job`]'s one NC program is on `masso`, a machine that
/// says nothing but its post, made of a file that named none.
fn run_in_order(job: &Job, wanted: &[usize]) -> (Vec<SetupRun>, Vec<String>) {
    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let models: Models<'_> = [("hinge", &model)].into_iter().collect();
    let threads = Threads::all().unwrap();
    let mut told = Vec::new();
    let runs = run_setups(
        job,
        wanted,
        &|i| {
            job.machines_of(i)
                .into_iter()
                .map(|m| m.map(str::to_string))
                .collect()
        },
        &models,
        (
            &threads,
            &camcraft_toolpath::control::Control::simulate_coarsely,
        ),
        &mut crate::Store::default(),
        &mut |ran| told.push(ran.result.setup.clone()),
    )
    .unwrap();
    (runs, told)
}

/// The CC116 findings of `ran`.
fn cc116(ran: &Ran) -> Vec<&checks::Finding> {
    ran.checks
        .groups
        .iter()
        .flat_map(|g| &g.findings)
        .filter(|f| f.code == "CC116")
        .collect()
}

/// Asked for the bottom alone, the top runs first, for the bottom to start
/// from; the bottom starts from it, says so, and passes CC116. Run alone,
/// as the app runs one setup, the bottom runs the top first too.
#[test]
fn asking_for_the_bottom_runs_the_top_first() {
    let job = two_sided();
    let (runs, told) = run_in_order(&job, &[1]);
    assert_eq!(told, ["finish", "bottom"]);
    let keys: Vec<_> = runs.iter().map(|(k, _)| k.clone()).collect();
    let masso = Some("masso".to_string());
    assert_eq!(keys, [(0, masso), (1, None)]);
    let (top, bottom) = (&runs[0].1, &runs[1].1);
    assert!(top.result.started_from.is_empty());
    assert!(cc116(top).is_empty());
    assert_eq!(bottom.result.started_from, ["finish"]);
    assert!(
        bottom.notes[1].starts_with(
            "starts from what 'finish' (its run for machine 'masso') left, carried onto a grid of "
        ),
        "{:?}",
        bottom.notes
    );
    let found = cc116(bottom);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].level, checks::Level::Pass, "{:?}", found[0]);
    assert_eq!(
        found[0].message,
        "This setup starts from the stock 'finish' left, and that setup passed its checks."
    );

    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let models: Models<'_> = [("hinge", &model)].into_iter().collect();
    let alone = run_setup_coarsely(&job, 1, &models, &[]).unwrap();
    assert_eq!(alone.result.started_from, ["finish"]);
    assert!(
        alone.result.keyframes.last().unwrap().unpack().unwrap()
            == bottom.result.keyframes.last().unwrap().unpack().unwrap()
    );
}

/// A whole job runs each setup once, each after the setups it starts from,
/// whichever order the file has them in.
#[test]
fn a_whole_job_runs_each_setup_once_in_order() {
    let job = two_sided();
    let (runs, told) = run_in_order(&job, &[0, 1]);
    assert_eq!(told, ["finish", "bottom"]);
    assert_eq!(runs.len(), 2);

    let mut turned = job.clone();
    turned.setups.reverse();
    turned.validate().unwrap();
    let (runs, told) = run_in_order(&turned, &[0, 1]);
    assert_eq!(told, ["finish", "bottom"]);
    let keys: Vec<_> = runs.iter().map(|(k, _)| k.clone()).collect();
    assert_eq!(keys, [(1, Some("masso".to_string())), (0, None)]);
}

/// A bottom whose top did not pass its checks still runs, and plays back,
/// but fails CC116 and is not posted. It fails nothing else, so it is run on
/// the grid the job asks for: on a coarse one the thin web that holds the
/// part is not there.
#[test]
fn a_bottom_from_a_top_that_failed_fails_cc116() {
    let job = two_sided();
    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let models: Models<'_> = [("hinge", &model)].into_iter().collect();
    let threads = Threads::all().unwrap();
    let mut top = run_setup(&job, 0, &models).unwrap();
    assert!(top.passed(), "{:?}", top.checks.failure_lines());
    top.checks.add_to_setup(checks::Finding {
        level: checks::Level::Fail,
        code: "CC101",
        message: "a failure made for the test".into(),
        detail: String::new(),
        at_move: None,
    });
    assert!(!top.passed());
    let control = Control::new(job.setups[1].operations.len());
    let bottom = run_setup_from(
        &job,
        (1, None),
        &models,
        &[],
        (LaidOut::Nothing, &[&top]),
        &control,
        &threads,
        &mut |_| {},
    )
    .unwrap();
    assert!(bottom.finished && bottom.result.is_clean());
    assert!(!bottom.result.operations[0].path.is_empty());
    assert!(
        camcraft_engine::run::replay::Replay::new(&job, &job.setups[1], &bottom.result).is_ok()
    );
    let found = cc116(&bottom);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].level, checks::Level::Fail);
    assert_eq!(
        bottom.checks.failure_lines(),
        [
            "CC116 setup bottom: This setup starts from the stock 'finish' left, and that setup \
             did not pass its checks. Do not run this program. (This setup is planned and \
             checked on the stock 'finish' left. Fix the problems in 'finish' first.)"
        ]
    );
    assert!(matches!(gate(&bottom, false), Err(SessionError::Refused)));
}

/// A bottom that starts from a top with no operation turned on is refused,
/// asked for alone or with the whole job, run as the app runs one setup, or
/// given a run of the top all the same: before anything runs, and never run
/// from a fresh block in the top's place. The top itself still runs.
#[test]
fn a_bottom_from_a_top_with_nothing_to_generate_is_refused() {
    let mut job = two_sided();
    for op in &mut job.setups[0].operations {
        op.enabled = false;
    }
    job.validate().unwrap();
    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let models: Models<'_> = [("hinge", &model)].into_iter().collect();
    let threads = Threads::all().unwrap();
    let want = JobError::StartHasNothing {
        setup: "bottom".into(),
        from: "finish".into(),
    };
    let refused = |r: Result<Ran, SessionError>| match r {
        Err(SessionError::Job(e)) => e == want,
        _ => false,
    };
    for wanted in [&[1][..], &[0, 1]] {
        let mut told = Vec::new();
        let r = run_setups(
            &job,
            wanted,
            &|_| vec![None],
            &models,
            (
                &threads,
                &camcraft_toolpath::control::Control::simulate_coarsely,
            ),
            &mut crate::Store::default(),
            &mut |ran| told.push(ran.result.setup.clone()),
        );
        assert!(
            matches!(&r, Err(SessionError::Job(e)) if *e == want),
            "{wanted:?}"
        );
        assert!(told.is_empty(), "{told:?}");
    }
    assert!(refused(run_setup(&job, 1, &models)));
    assert!(check_runnable(&job, 1, None, &|_| true).is_err_and(|e| e == want));
    let top = run_setup_coarsely(&job, 0, &models, &[]).unwrap();
    assert!(refused(run_setup_from(
        &job,
        (1, None),
        &models,
        &[],
        (LaidOut::Nothing, &[&top]),
        &Control::new(job.setups[1].operations.len()),
        &threads,
        &mut |_| {},
    )));
}

/// The two-sided fixture, its top setup run, its bottom run from what the
/// top left, and the bottom run again from a fresh block, as the fixture
/// with `starts_from` taken out has it; each with how long its run took, in
/// seconds. The job, and the job without the key.
fn two_sides_runs() -> (Job, Job, [(Ran, f64); 3]) {
    use std::time::Instant;

    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/jobs/two-sides.camcraft");
    let job = crate::read_job(&file).unwrap();
    let dir = crate::files::fs::job_dir(&file);
    let threads = Threads::all().unwrap();
    let loaded = threads
        .install(|| crate::load_models(&job, &dir, &[0, 1]))
        .unwrap();
    let models = crate::models_of(&loaded);
    let run = |job: &Job, index: usize, from: &[&Ran]| {
        let control = Control::new(job.setups[index].operations.len());
        // Read what each tool meets, as the app and `--chips` do.
        control.read_chips();
        let t = Instant::now();
        let ran = run_setup_from(
            job,
            (index, None),
            &models,
            &[],
            (LaidOut::Nothing, from),
            &control,
            &threads,
            &mut |_| {},
        )
        .unwrap();
        (ran, t.elapsed().as_secs_f64())
    };
    let top = run(&job, 0, &[]);
    let carried = run(&job, 1, &[&top.0]);
    let mut off = job.clone();
    off.setups[1].starts_from = None;
    let fresh = run(&off, 1, &[]);
    (job, off, [top, carried, fresh])
}

/// The two-sided fixture's top setup and its bottom setup measured, the
/// bottom starting from what the top left and from a fresh block, by the
/// measures the checks and the app read from what each tool met
/// (`crate::checks::sense::sense_of`, decision 0058): what each operation removes,
/// how far its fed moves go through material and through air, its entries
/// and those that took less than the tool's own body, its lifts and those
/// that could have stayed down; with its rapids, its moves up at rapid, its
/// time at the feeds asked, every check that is not a pass, and how long the
/// run took. Where `CAMCRAFT_MEASURE_OUT` names a folder, each operation's
/// moves, each marked in material where its tool met any, and each setup's
/// material before and after, are written there, for a picture. By hand, in
/// a release build: `cargo test --release -p camcraft-session --lib
/// runs::run::tests::two_sides_measured -- --ignored --nocapture`.
#[test]
#[ignore = "by hand: a measurement (scripts/by-hand.txt)"]
fn two_sides_measured() {
    use std::fmt::Write as _;

    use camcraft_sim::stock::Stock;
    use camcraft_toolpath::load::sense::{Kind, seconds_of};
    use camcraft_toolpath::path::toolpath::MoveRole;

    let (job, off, [(top, top_s), (carried, carried_s), (fresh, fresh_s)]) = two_sides_runs();
    let out = std::env::var_os("CAMCRAFT_MEASURE_OUT").map(std::path::PathBuf::from);

    // A stock's tops and how much material each column holds, every
    // `stride`th column, as text: `nx ny x0 y0 step`, then a line a row.
    let field = |stock: &Stock| {
        let f = stock.top();
        let stride = f.nx().max(f.ny()).div_ceil(700).max(1);
        let (nx, ny) = (f.nx().div_ceil(stride), f.ny().div_ceil(stride));
        let mut text = format!(
            "{nx} {ny} {} {} {}\n",
            f.origin().x,
            f.origin().y,
            f.pitch() * f64::from(stride)
        );
        for iy in (0..f.ny()).step_by(stride as usize) {
            let row: Vec<String> = (0..f.nx())
                .step_by(stride as usize)
                .map(|ix| {
                    let held = stock.standing(ix, iy, f64::NEG_INFINITY, f64::INFINITY);
                    format!("{:.3}:{:.3}", f.get(ix, iy).unwrap_or(0.0), held)
                })
                .collect();
            text.push_str(&row.join(" "));
            text.push('\n');
        }
        text
    };

    let runs = [
        ("top", &job, &top, top_s),
        ("bottom-carried", &job, &carried, carried_s),
        ("bottom-fresh", &off, &fresh, fresh_s),
    ];
    for (name, job, ran, secs) in runs {
        let index = usize::from(name != "top");
        println!(
            "== {name}: run {secs:.1} s, grid {:.4} mm, started from {:?}",
            ran.result.keyframes[0].pitch(),
            ran.result.started_from
        );
        let (mut all_in, mut all_air, mut all_removed) = (0.0, 0.0, 0.0);
        for (k, op) in ran.result.operations.iter().enumerate() {
            let spec = &job.setups[index].operations[k];
            // The run reads what each tool meets, as `two_sides_runs` asks.
            let sense = crate::checks::sense::sense_of(op, spec, None, (None, None)).unwrap();
            let met = op.engagement.as_deref().unwrap();
            let air: f64 = sense.air.iter().map(|&(_, mm)| mm).sum();
            let (mut fed, mut rapids, mut rapid_mm, mut ups) = (0.0, 0_usize, 0.0, 0_usize);
            let mut rows = String::from("x0,y0,z0,x1,y1,z1,role,in\n");
            for (i, (from, m)) in op.path.steps().enumerate() {
                let Some(f) = from else {
                    continue;
                };
                let len = m.length(f);
                if Kind::of(m).is_some() {
                    fed += len;
                } else {
                    rapids += 1;
                    rapid_mm += len;
                }
                if matches!(m.role, MoveRole::Rapid | MoveRole::Link | MoveRole::Retract)
                    && m.to.z > f.z + 1e-9
                {
                    ups += 1;
                }
                let _ = writeln!(
                    rows,
                    "{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:?},{}",
                    f.x,
                    f.y,
                    f.z,
                    m.to.x,
                    m.to.y,
                    m.to.z,
                    m.role,
                    u8::from(met.met(i).engaged())
                );
            }
            let seconds: f64 = seconds_of(&op.path, None).iter().sum();
            println!(
                "  {}: removed {:.0} mm3; fed {:.0} mm in material, {air:.0} mm in air \
                 ({:.1} %); {} entries, {} took less than the tool; {} lifts, {} could \
                 have stayed down; {rapids} rapids, {rapid_mm:.0} mm; {ups} moves up at \
                 rapid; {:.0} s at the feeds asked",
                op.name,
                op.sim.removed_mm3,
                fed - air,
                100.0 * air / fed.max(1e-9),
                sense.entries.len(),
                sense.starved().count(),
                sense.lifts.len(),
                sense.needless().count(),
                seconds
            );
            all_in += fed - air;
            all_air += air;
            all_removed += op.sim.removed_mm3;
            if let Some(out) = &out {
                let path = out.join(format!("{name}-{k}-{}.csv", op.name.replace(' ', "_")));
                std::fs::write(path, rows).unwrap();
            }
        }
        println!(
            "  all: removed {all_removed:.0} mm3; fed {all_in:.0} mm in material, \
             {all_air:.0} mm in air ({:.1} %)",
            100.0 * all_air / (all_in + all_air).max(1e-9)
        );
        let mut passed = 0;
        for g in &ran.checks.groups {
            for f in &g.findings {
                if f.level == checks::Level::Pass {
                    passed += 1;
                } else {
                    println!("  {:?} {}", f.level, f.line(g));
                }
            }
        }
        println!("  {passed} checks passed; posts: {}", ran.passed());
        if let Some(out) = &out {
            let first = ran.result.keyframes[0].unpack().unwrap();
            let last = ran.result.keyframes.last().unwrap().unpack().unwrap();
            std::fs::write(out.join(format!("{name}-start.txt")), field(&first)).unwrap();
            std::fs::write(out.join(format!("{name}-end.txt")), field(&last)).unwrap();
        }
    }
}

/// How long reading what each tool meets takes, on the two-sided fixture's
/// top setup, which starts from a fresh block, and on its bottom, carried
/// from what the top left: each operation's path swept from the material
/// before it, alone and with the reading, in turn, seven rounds; the best,
/// the median and the worst of each, in seconds. By hand, in a release
/// build: `cargo test --release -p camcraft-session --lib
/// runs::run::tests::two_sides_reading_timed -- --ignored --nocapture`.
#[test]
#[ignore = "by hand: a timing (scripts/by-hand.txt)"]
fn two_sides_reading_timed() {
    use std::time::Instant;

    use camcraft_engine::run::cutting_tool;
    use camcraft_toolpath::load::{Reading, Recorder};
    use camcraft_toolpath::path::simadapt::sim_moves;

    let (job, _, [(top, _), (carried, _), _]) = two_sides_runs();
    let spread = |mut t: Vec<f64>| {
        t.sort_by(f64::total_cmp);
        let at = |k: usize| t.get(k).copied().unwrap_or(f64::NAN);
        format!("{:.4} {:.4} {:.4}", at(0), at(t.len() / 2), at(t.len() - 1))
    };
    for (name, index, ran) in [("top", 0, &top), ("bottom-carried", 1, &carried)] {
        for (k, op) in ran.result.operations.iter().enumerate() {
            let spec = &job.setups[index].operations[k];
            let tool = cutting_tool(&job, spec).unwrap();
            let flutes = job.tool_for(spec).and_then(|t| t.flutes);
            let start = ran.result.keyframes[k].unpack().unwrap();
            let moves = sim_moves(&op.path);
            let (mut alone, mut read) = (Vec::new(), Vec::new());
            for _ in 0..7 {
                let mut stock = start.clone();
                let t = Instant::now();
                stock.apply(&moves, &tool);
                alone.push(t.elapsed().as_secs_f64());
                let mut stock = start.clone();
                let t = Instant::now();
                let mut recorder = Recorder::new(tool.base(), flutes, &stock).unwrap();
                {
                    let mut reading = Reading::new(Some(&mut recorder), op.path.moves(), 0);
                    stock.apply_watched(&moves, &tool, &mut reading);
                }
                std::hint::black_box(recorder.finish());
                read.push(t.elapsed().as_secs_f64());
            }
            println!(
                "{name} {}: swept alone {}; with the reading {} (best, median, worst, s)",
                op.name,
                spread(alone),
                spread(read)
            );
        }
    }
}

/// What a person is to look at in the example job, on its machine as the
/// app runs it: no failure, and two warnings, a check's (CC258) and the
/// finish's own, each after its place. The app's dock counts these, its
/// tree's mark and hover say them and its Checks window lists them, so the
/// three say the same.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_example_jobs_warnings_are_counted_once() {
    use camcraft_toolpath::threads::Threads;

    use crate::files::fs::job_dir;
    use crate::{load_models, models_of, read_job};

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rail-jig.camcraft");
    let job = read_job(&path).unwrap();
    let loaded = load_models(&job, &job_dir(&path), &[0]).unwrap();
    let models = models_of(&loaded);
    let control = Control::new(job.setups[0].operations.len());
    let ran = run_setup_watched(
        &job,
        0,
        Some("router"),
        &models,
        &[],
        LaidOut::Nothing,
        &control,
        &Threads::all().unwrap(),
        &mut |_| {},
    )
    .unwrap();
    let look = ran.to_look_at();
    assert!(look.failures.is_empty(), "{:?}", look.failures);
    let lines: Vec<String> = look.warnings.iter().map(Warned::line).collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        matches!(look.warnings[0], Warned::Check(_, f) if f.code == "CC258"),
        "{lines:?}"
    );
    assert!(
        lines[1].starts_with("2. finish: The tool's shank or holder would hit the stock"),
        "{lines:?}"
    );
}
