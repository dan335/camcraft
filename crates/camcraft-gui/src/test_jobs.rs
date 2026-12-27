//! Jobs for tests: run the way the app runs them.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use camcraft_job::Job;
use camcraft_session::{LaidOut, Ran, load_models, models_of, run_setup_on, run_setup_watched};
use camcraft_toolpath::control::Control;
use camcraft_toolpath::threads::Threads;

/// Each job run so far, from the folder its models were found from: run
/// once, by whichever test asks first, and the others wait for that run.
type Runs = Mutex<Vec<(Job, PathBuf, Arc<OnceLock<Ran>>)>>;

/// A job read from its text as the app reads a file: one of an older
/// format taken through the steps to this one.
pub fn read(text: &str) -> Result<Job, camcraft_session::SessionError> {
    camcraft_session::parse_job(text, "test")
}

/// Load `job`'s models from `dir` and run its first setup, reading what each
/// tool meets as the app does: once for each job and folder, by whichever
/// test asks first, and each given its own copy. The same job runs to the
/// same result whoever asks and however often (decision 0043); several tests
/// run the example job unchanged, and this runs it once for them all.
///
/// # Panics
///
/// When a model does not load or the setup does not run: a test's job must.
#[allow(clippy::unwrap_used)]
pub fn run_setup_zero(job: &Job, dir: &Path) -> Ran {
    static RUNS: Runs = Mutex::new(Vec::new());
    let once = {
        let mut runs = RUNS.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, _, once)) = runs.iter().find(|(j, d, _)| j == job && d == dir) {
            Arc::clone(once)
        } else {
            let once = Arc::new(OnceLock::new());
            runs.push((job.clone(), dir.to_path_buf(), Arc::clone(&once)));
            once
        }
    };
    once.get_or_init(|| {
        let loaded = load_models(job, dir, &[0]).unwrap();
        let control = Control::new(job.setups.first().map_or(0, |s| s.operations.len()));
        control.read_chips();
        // The app's tests ask what it shows of a run, not how well it cut.
        control.simulate_coarsely();
        run_setup_watched(
            job,
            0,
            job.first_machine(0),
            &models_of(&loaded),
            &[],
            LaidOut::Nothing,
            &control,
            &Threads::all().unwrap(),
            &mut |_| {},
        )
        .unwrap()
    })
    .clone()
}

/// Load `job`'s models from `dir` and run setup `index` after the setups it
/// starts from, as the session runs it ([`run_setup_on`]): its first keyframe
/// is what they left. Run afresh for each caller.
///
/// # Panics
///
/// When a model does not load or a setup does not run: a test's job must.
#[allow(clippy::unwrap_used)]
pub fn run_setup_after_its_starts(job: &Job, dir: &Path, index: usize) -> Ran {
    let mut setups = job.starts(index).unwrap();
    setups.push(index);
    let loaded = load_models(job, dir, &setups).unwrap();
    run_setup_on(job, index, &models_of(&loaded), &Threads::all().unwrap()).unwrap()
}
