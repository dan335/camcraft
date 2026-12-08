//! The keys the app makes of what a setup is made from now are the keys a
//! run of it is stamped with ([decision 0086]): for every job held in the
//! repository, each setup for each machine it is generated for, and for a
//! job using each tool of the System library in turn. What 0.19.0 got wrong
//! (a machine read one way where a run was kept and another where it was
//! compared) cannot come back unseen. And a frame in which nothing changed
//! makes no key.
//!
//! [decision 0086]: ../../../../docs/decisions/0086-a-run-is-kept-by-what-each-stage-is-made-from.md

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use camcraft_core::arrange::arrange;
use camcraft_core::job::{StrategySpec, ToolSpec};
use camcraft_core::run::Plan;
use camcraft_geom::topology::Body;
use camcraft_session::stage::SetupKeys;

use super::*;
use crate::worker::{Reply, Request, execute};

/// `doc`'s models loaded as the app loads them, and its sheets arranged as
/// the worker arranges them.
fn load(doc: &mut Document) {
    let dir = doc.dir();
    for (def, key, _) in doc.wanted_loads() {
        doc.loading(&def.name, key.clone());
        let loaded = camcraft_session::load_job_model(&dir, &def, doc.job.tolerance).map(|m| {
            let bvh = Arc::new(MeshBvh::new(m.mesh()));
            (Arc::new(m), bvh)
        });
        doc.loaded(&def.name, &key, loaded);
    }
    if let Some(a) = doc.arrange_wanted() {
        let bodies: BTreeMap<&str, &Body> = a
            .models
            .iter()
            .map(|(n, m)| (n.as_str(), &m.body))
            .collect();
        let mut outlines = a.outlines;
        let arranged = arrange(&a.job, &bodies, &mut outlines, &a.control.watch(0));
        doc.arranged(a.seq, a.key, arranged, outlines);
    }
}

/// Setup `index` of `doc` run for machine `machine` as the app sends a run
/// to its worker, given what the app gives it, but every operation left out,
/// so it is quick: the keys the app made before it, and the keys it was
/// stamped with. The run is taken in, for a setup that starts from it.
fn keys_before_and_after(
    doc: &mut Document,
    index: usize,
    machine: Option<&str>,
) -> (Arc<SetupKeys>, SetupKeys) {
    let name = doc.job.setups[index].name.clone();
    let before = doc.keys_now(index, machine).unwrap();
    let operations = doc.job.setups[index].operations.len();
    let plans = vec![Plan::Skip; operations];
    let control = Control::new(operations);
    let request = Request::Run {
        job: Box::new(doc.job.clone()),
        setup: index,
        machine: machine.map(str::to_string),
        models: doc.models_for_run(index).unwrap(),
        arrangement: doc.arrangement_for(index).unwrap(),
        plans: plans.clone(),
        again: None,
        laid_out: doc.laid_out_for_run(index),
        from: doc.start_runs(index, machine).unwrap(),
        control: control.clone(),
    };
    let seq = doc.started_for(&name, machine, control, &plans);
    let Reply::Ran(ran) = execute(request, &mut |_| {}) else {
        panic!("no run");
    };
    let stamped = match ran.as_ref() {
        Ok((ran, _)) => ran.keys.clone(),
        Err(e) => panic!("{name}: {e}"),
    };
    doc.finished(seq, *ran);
    (before, stamped)
}

/// For each setup of `doc`, in an order each runs after those it starts
/// from, and each machine it is generated for: the keys the app makes
/// equal those its run is stamped with. How many were held.
fn keys_hold(doc: &mut Document, what: &str) -> usize {
    let mut held = 0;
    let mut done = vec![false; doc.job.setups.len()];
    while done.iter().any(|d| !d) {
        let ready = (0..done.len()).find(|&i| {
            !done[i]
                && doc
                    .job
                    .starts(i)
                    .unwrap_or_default()
                    .iter()
                    .all(|&e| done[e])
        });
        let Some(index) = ready else {
            panic!("{what}: setups that start from each other round a loop");
        };
        done[index] = true;
        let machines: Vec<Option<String>> = doc
            .job
            .machines_of(index)
            .into_iter()
            .map(|m| m.map(str::to_string))
            .collect();
        for machine in machines {
            let (before, stamped) = keys_before_and_after(doc, index, machine.as_deref());
            assert!(
                *before == stamped,
                "{what}, setup {index}, machine {machine:?}: {before:?} against {stamped:?}"
            );
            held += 1;
        }
    }
    held
}

/// Every job file in `dir`.
fn jobs_in(dir: &Path) -> Vec<PathBuf> {
    let mut jobs: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "camcraft"))
        .collect();
    jobs.sort();
    jobs
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_keys_before_a_run_are_the_keys_it_is_stamped_with() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jobs: Vec<PathBuf> = jobs_in(&root.join("fixtures/jobs"))
        .into_iter()
        .chain(jobs_in(&root.join("examples")))
        .collect();
    assert!(jobs.len() >= 9, "{jobs:?}");
    for path in jobs {
        let what = path.file_name().unwrap().to_string_lossy().into_owned();
        let job = camcraft_session::read_job(&path).unwrap();
        let mut doc = Document::opened(1, Some(path), job);
        load(&mut doc);
        let held = keys_hold(&mut doc, &what);
        assert!(held > 0, "{what}: nothing run");
    }
}

/// A job whose one operation is cut with each tool of the System library in
/// turn, as the app puts one in: its keys before a run are its run's.
#[test]
fn each_system_tool_keeps_its_keys() {
    let (mut doc, setup) = with_plate();
    let op = doc
        .add_operation(&setup, StrategySpec::Parallel { angle: 0.0 })
        .unwrap();
    let mut tools = 0;
    for (folder, name, tool) in camcraft_session::library::system::system_library().walk() {
        doc.job.tools.insert("t".into(), tool.clone());
        doc.job.setups[0].operations[op].tool = Some("t".into());
        let machine = doc.shown_machine(0).map(str::to_string);
        let (before, stamped) = keys_before_and_after(&mut doc, 0, machine.as_deref());
        assert!(*before == stamped, "{folder:?} {name}");
        tools += 1;
    }
    assert!(tools > 20, "{tools}");
}

/// What the tree asks every frame, asked twice with nothing changed between:
/// the second time makes no key. A change to the job makes them again.
/// What the stock is made of changed on a generated setup: the app asks for
/// its last run read again alone, and the run it gets back keeps every
/// operation, finished. A feed changed asks for a run, as before.
#[test]
fn a_material_changed_asks_for_the_last_run_read_alone() {
    use camcraft_core::job::{Material, MaterialKind, ToolKind};
    use camcraft_core::run::Made;
    let (mut doc, setup) = with_plate();
    doc.job.tools.insert(
        "t".into(),
        ToolSpec {
            kind: ToolKind::Flat,
            diameter: 3.0,
            flute_length: Some(20.0),
            stickout: Some(25.0),
            ..ToolSpec::default()
        },
    );
    let op = doc
        .add_operation(&setup, StrategySpec::Parallel { angle: 0.0 })
        .unwrap();
    doc.job.setups[0].operations[op].tool = Some("t".into());
    // The setup run as the app runs it: whether it was asked read alone.
    let run = |doc: &mut Document| -> bool {
        let machine = doc.shown_machine_of(&setup);
        doc.refresh_layout(&setup);
        let (seq, request) = doc.start_run(&setup, machine.as_deref()).unwrap();
        let alone = matches!(&request, Request::Run { again: Some(_), .. });
        let Reply::Ran(ran) = execute(request, &mut |_| {}) else {
            panic!("no run")
        };
        doc.finished(seq, *ran);
        alone
    };
    assert!(!run(&mut doc), "nothing to read again");

    let was = doc.job.stocks[0].material;
    doc.job.stocks[0].material = Some(Material::of(
        if was.is_some_and(|m| m.kind == MaterialKind::Softwood) {
            MaterialKind::Hardwood
        } else {
            MaterialKind::Softwood
        },
    ));
    doc.invalidate_changed_operations();
    assert!(run(&mut doc), "read alone");
    let ran = &doc.setups[&setup].ran.as_ref().unwrap().ran;
    assert!(ran.finished);
    assert!(ran.result.operations.iter().all(|o| o.made == Made::Kept));
    assert!(doc.wanting_runs().is_empty());

    doc.job.setups[0].operations[op].passes.feed += 100.0;
    doc.invalidate_changed_operations();
    assert!(!run(&mut doc), "a feed is not read alone");
}

#[test]
fn a_frame_with_nothing_changed_makes_no_key() {
    let (mut doc, setup) = with_plate();
    doc.job.tools.insert("t".into(), ToolSpec::default());
    let op = doc
        .add_operation(&setup, StrategySpec::Parallel { angle: 0.0 })
        .unwrap();
    doc.job.setups[0].operations[op].tool = Some("t".into());
    let machine = doc.shown_machine(0).map(str::to_string);
    let _ = keys_before_and_after(&mut doc, 0, machine.as_deref());
    let frame = |doc: &mut Document| {
        doc.invalidate_changed_operations();
        doc.stop_changed_runs();
        let _ = doc.wanting_runs();
        let _ = doc.worst_status(&setup);
        let _ = doc.op_statuses(&setup);
        let _ = doc.refresh_layout(&setup);
        let _ = doc.plans(0, None);
    };
    frame(&mut doc);
    let made = doc.keys_made_so_far();
    frame(&mut doc);
    frame(&mut doc);
    assert_eq!(
        doc.keys_made_so_far(),
        made,
        "made again with nothing changed"
    );
    doc.job.setups[0].operations[op].passes.feed += 1.0;
    frame(&mut doc);
    assert!(doc.keys_made_so_far() > made, "not made again for a change");
}
