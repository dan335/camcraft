use super::*;
use std::collections::BTreeMap;
use std::path::Path;

use camcraft_session::Models;
use camcraft_session::files::fs::job_dir;
use std::time::{Duration, Instant};

fn wait(worker: &mut Worker) -> (DocId, Task, Reply) {
    wait_telling(worker, &mut |_| {})
}

/// The answer, telling `word` each word that comes on the way to it.
fn wait_telling(worker: &mut Worker, word: &mut dyn FnMut(&Reply)) -> (DocId, Task, Reply) {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        for reply in worker.poll() {
            // Word on the way is not the answer.
            if matches!(reply.2, Reply::Progress(_) | Reply::SoFar(_)) {
                word(&reply.2);
            } else {
                return reply;
            }
        }
        assert!(Instant::now() < deadline, "the worker never replied");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A run through the worker is the CLI's run: the same result as calling the
/// session directly with the same job and models.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_run_through_the_worker_matches_the_session_directly() {
    let example =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rail-jig.camcraft");
    let mut worker = Worker::default();
    let ctx = egui::Context::default();
    worker.start(&ctx, 7, Task::Open, Request::Open { path: example });
    assert!(!worker.idle());
    let (doc, task, Reply::Opened(path, opened)) = wait(&mut worker) else {
        panic!("expected an opened job");
    };
    assert_eq!((doc, task), (7, Task::Open));
    let file = (*opened).unwrap();
    let job = file.job;
    let def = job.models[0].clone();
    let key = crate::document::ModelKey::of(&job_dir(&path), &def, job.tolerance);
    worker.start(
        &ctx,
        7,
        Task::Load {
            what: crate::document::SlotOf::Model(def.name.clone()),
            key,
        },
        Request::Load {
            dir: job_dir(&path),
            model: def.clone(),
            tolerance: job.tolerance,
        },
    );
    let (_, _, Reply::Loaded(model)) = wait(&mut worker) else {
        panic!("expected a model");
    };
    let model = model.unwrap().0;
    // The model's content as it was loaded, by where the job finds it.
    let contents = HashMap::from([(
        camcraft_session::files::fs::resolve(&job_dir(&path), &def.path),
        model.content.clone().unwrap(),
    )]);
    // Each part where its file puts it, as the example's are.
    let parts = job
        .layouts
        .iter()
        .flat_map(|l| {
            l.parts
                .iter()
                .enumerate()
                .map(|(i, p)| (l.name.clone(), i, p))
        })
        .map(|(l, i, p)| {
            assert_eq!(p.transform, Transform::default());
            (l, i)
        })
        .map(|at| (at, model.clone()))
        .collect();
    let models = Given {
        files: BTreeMap::from([(def.name.clone(), model)]),
        parts,
    };

    // Something quicker than the example's roughing: its finish alone.
    let mut job = job;
    job.setups[0].operations.remove(0);
    job.tolerance = 0.1;
    let task = Task::Run {
        setup: "top".into(),
        seq: 1,
    };
    worker.start(
        &ctx,
        7,
        task.clone(),
        Request::Run {
            job: Box::new(job.clone()),
            setup: 0,
            // Its NC program's, which it is posted for.
            machine: job.first_machine(0).map(str::to_string),
            models: models.clone(),
            arrangement: Arc::new(camcraft_engine::arrange::Arrangement::default()),
            plans: Vec::new(),
            again: None,
            laid_out: LaidOut::Nothing,
            from: Vec::new(),
            control: camcraft_toolpath::control::Control::new(job.setups[0].operations.len()),
        },
    );
    assert!(!worker.idle());
    // What it has made comes as it is made, laid out for drawing, before the
    // answer.
    let mut so_far = Vec::new();
    let (_, _, Reply::Ran(ran)) = wait_telling(&mut worker, &mut |r| {
        if let Reply::SoFar(s) = r {
            so_far.push(s.0.result.operations.len());
        }
    }) else {
        panic!("expected a run");
    };
    assert_eq!(so_far, [1], "one operation, told once it was made");
    let (ran, scene) = (*ran).unwrap();
    assert!(worker.idle());

    let arrangement = camcraft_engine::arrange::Arrangement::default();
    let refs: Models<'_> = models.models(&arrangement);
    let direct = camcraft_session::run_setup(&job, 0, &refs).unwrap();
    let (a, b) = (&ran.result, &direct.result);
    assert_eq!(a.operations.len(), b.operations.len());
    for (x, y) in a.operations.iter().zip(&b.operations) {
        assert_eq!(x.passes, y.passes);
        assert_eq!(x.path.moves(), y.path.moves(), "{}: paths differ", x.name);
    }
    assert_eq!(a.verify.compared, b.verify.compared);
    assert_eq!(a.is_clean(), b.is_clean());
    // Its toolpaths come laid out for drawing, as the run made them.
    let drawn = crate::from_run::scene_of(&job, &job.setups[0], job.first_machine(0), (a, &[]));
    assert_eq!(scene.segments, drawn.segments);
    assert!(!scene.segments.is_empty());

    // Posted through the worker: rendered, as the session renders them,
    // then written.
    let dir = std::env::temp_dir().join(format!("camcraft-worker-post-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // Its NC program writing into a folder of the test's own.
    let mut into = job.clone();
    into.outputs[0].folder = Some(dir.display().to_string());
    worker.start(
        &ctx,
        7,
        Task::Post {
            outputs: vec![job.outputs[0].name.clone()],
            auto: false,
        },
        Request::Post {
            job: Box::new(into.clone()),
            outputs: into.outputs.clone(),
            runs: vec![(0, ran.machine.clone(), ran.clone())],
            job_dir: job_dir(&path),
            models: contents,
        },
    );
    let (_, _, Reply::Planned(planned)) = wait(&mut worker) else {
        panic!("expected programs");
    };
    let plan = (*planned).unwrap();
    let outputs: Vec<_> = into.outputs.iter().collect();
    let direct = camcraft_session::plan_posting(
        &into,
        &outputs,
        &|_, _| Some(&ran),
        &job_dir(&path),
        None,
        None,
    )
    .unwrap();
    let files: Vec<(PathBuf, String)> = plan
        .programs
        .iter()
        .map(|p| (p.path.clone(), p.text.clone()))
        .collect();
    assert!(!files.is_empty());
    assert!(
        files
            .iter()
            .map(|(p, _)| p)
            .eq(direct.programs.iter().map(|p| &p.path))
    );
    // Recorded from the model as it was loaded, as the command line records
    // it from its file read now: the same.
    assert!(!plan.posted.is_empty());
    assert_eq!(plan.posted, direct.posted);
    let task = Task::Write {
        outputs: vec![into.outputs[0].name.clone()],
        auto: false,
        refused: Vec::new(),
        posted: plan.posted.clone(),
    };
    worker.start(
        &ctx,
        7,
        task,
        Request::Write {
            posting: Box::new(plan),
            replace: false,
        },
    );
    let (_, _, Reply::Written(written)) = wait(&mut worker) else {
        panic!("expected programs written");
    };
    assert_eq!(written.unwrap().programs, files.len());
    for (path, text) in &files {
        assert_eq!(&std::fs::read_to_string(path).unwrap(), text);
    }
}

/// How long the app takes to generate each kept job's every setup, as its
/// worker does it, the toolpaths laid out for drawing as each operation is
/// made and at the end: reading what each tool meets, as the app always does
/// (decision 0056), and not. The fastest of three each way. A measurement,
/// not a check: run with `--ignored --nocapture`, in release.
#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn generate_times() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jobs = [
        "examples/rail-jig.camcraft",
        "examples/sheet.camcraft",
        "fixtures/jobs/dish.camcraft",
        "fixtures/jobs/ops-3d.camcraft",
        "fixtures/jobs/passes.camcraft",
        "fixtures/jobs/slotted.camcraft",
    ];
    let only = std::env::var("CAMCRAFT_TIMES").ok();
    println!("| Job | Not read | Read | More |");
    println!("|---|---:|---:|---:|");
    for file in jobs
        .iter()
        .filter(|f| only.as_ref().is_none_or(|o| f.contains(o.as_str())))
    {
        let path = root.join(file);
        let job = camcraft_session::read_job(&path).unwrap();
        let dir = job_dir(&path);
        let all: Vec<usize> = (0..job.setups.len()).collect();
        let loaded = camcraft_session::load_models(&job, &dir, &all).unwrap();
        let mut models = Given {
            files: loaded
                .models
                .into_iter()
                .map(|(n, m)| (n, Arc::new(m)))
                .collect(),
            parts: loaded
                .placed
                .into_iter()
                .map(|(at, m)| (at, Arc::new(m)))
                .collect(),
        };
        // A part where its file puts it is its file's model.
        for l in &job.layouts {
            for (i, p) in l.parts.iter().enumerate() {
                let at = (l.name.clone(), i);
                if !models.parts.contains_key(&at) {
                    let m = models.files[&p.model].clone();
                    models.parts.insert(at, m);
                }
            }
        }
        let arrangement = Arc::new(loaded.arrangement);
        let generate = |read: bool| {
            let started = Instant::now();
            for setup in 0..job.setups.len() {
                let control = Control::new(job.setups[setup].operations.len());
                if read {
                    control.read_chips();
                }
                let reply = execute(
                    Request::Run {
                        job: Box::new(job.clone()),
                        setup,
                        machine: None,
                        models: models.clone(),
                        arrangement: Arc::clone(&arrangement),
                        plans: Vec::new(),
                        again: None,
                        laid_out: LaidOut::Nothing,
                        from: Vec::new(),
                        control,
                    },
                    &mut |_| {},
                );
                let Reply::Ran(ran) = reply else {
                    panic!("{file}: no run");
                };
                (*ran).unwrap();
            }
            started.elapsed().as_secs_f64()
        };
        let fastest = |read: bool| (0..3).map(|_| generate(read)).fold(f64::INFINITY, f64::min);
        let (not, read) = (fastest(false), fastest(true));
        let name = std::path::Path::new(file)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        println!(
            "| {name} | {not:.2} s | {read:.2} s | {:+.0}% |",
            100.0 * (read - not) / not
        );
    }
}

#[test]
fn errors_come_back_as_replies() {
    let mut worker = Worker::default();
    worker.start(
        &egui::Context::default(),
        1,
        Task::Open,
        Request::Open {
            path: PathBuf::from("no-such-job.camcraft"),
        },
    );
    match wait(&mut worker) {
        (1, Task::Open, Reply::Opened(path, r))
            if path == Path::new("no-such-job.camcraft")
                && matches!(*r, Err(SessionError::JobIo { .. })) => {}
        other => panic!("expected a read error, got {other:?}"),
    }
}
