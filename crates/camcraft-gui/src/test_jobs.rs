//! Jobs for tests: run the way the app runs them.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use camcraft_job::Job;
#[cfg(feature = "ui-snapshots")]
use camcraft_session::run_setup_on;
use camcraft_session::{LaidOut, Ran, load_models, models_of, run_setup_watched};
use camcraft_toolpath::control::Control;
use camcraft_toolpath::threads::Threads;

use crate::worker::Request;

/// Each job run so far, from the folder its models were found from, on one
/// grid: run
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
/// On a coarse grid ([`Control::simulate_coarsely`]), as they ask what the app
/// shows of a run. One that measures the cut asks [`run_setup_zero_finely`];
/// one that holds another run to this one asks a coarse grid of that too.
///
/// # Panics
///
/// When a model does not load or the setup does not run: a test's job must.
pub fn run_setup_zero(job: &Job, dir: &Path) -> Ran {
    static RUNS: Runs = Mutex::new(Vec::new());
    run_once(&RUNS, job, dir, true)
}

/// As [`run_setup_zero`], on the grid the job asks for: for a test that
/// measures the cut, and for a measurement run by hand.
pub fn run_setup_zero_finely(job: &Job, dir: &Path) -> Ran {
    static RUNS: Runs = Mutex::new(Vec::new());
    run_once(&RUNS, job, dir, false)
}

/// `request`, a run the app asks its worker for, on a coarse grid
/// ([`Control::simulate_coarsely`]): for a test of what the app keeps, shows
/// or marks out of date, which measures no cut. A run held to it asks a coarse
/// grid too.
pub fn coarsely(request: Request) -> Request {
    if let Request::Run { control, .. } = &request {
        control.simulate_coarsely();
    }
    request
}

/// What `runs` holds of `job` from `dir`, run now where it holds nothing.
#[allow(clippy::unwrap_used)]
fn run_once(runs: &Runs, job: &Job, dir: &Path, coarsely: bool) -> Ran {
    let once = {
        let mut runs = runs.lock().unwrap_or_else(PoisonError::into_inner);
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
        if coarsely {
            control.simulate_coarsely();
        }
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
#[cfg(feature = "ui-snapshots")]
#[allow(clippy::unwrap_used)]
pub fn run_setup_after_its_starts(job: &Job, dir: &Path, index: usize) -> Ran {
    let mut setups = job.starts(index).unwrap();
    setups.push(index);
    let loaded = load_models(job, dir, &setups).unwrap();
    run_setup_on(job, index, &models_of(&loaded), &Threads::all().unwrap()).unwrap()
}

/// The machine [`untitled`]'s program is on.
pub const MACHINE: &str = "My machine";

/// A new job on a machine, [`MACHINE`], that says nothing but its post.
pub fn untitled(
    id: crate::worker::DocId,
    unit: camcraft_job::LengthUnit,
) -> crate::document::Document {
    let machine = camcraft_job::Machine::default();
    crate::document::Document::untitled(id, unit, Some((MACHINE, &machine)))
}

/// No tool and no machine of the person's.
#[cfg(feature = "ui-snapshots")]
pub fn no_libraries() -> camcraft_session::library::follow::Libraries<'static> {
    camcraft_session::library::follow::Libraries {
        tools: None,
        machines: None,
    }
}

/// What program `program` of `doc` would record, posted now, of its files as
/// the job has them on disk: none written.
#[allow(clippy::unwrap_used)]
pub fn would_record(
    doc: &crate::document::Document,
    (machine, setup): (&str, &str),
) -> camcraft_session::Posted {
    use camcraft_session::posting::fingerprint::{fingerprint, operation_fingerprints};
    let of = doc.job.program(machine, setup).unwrap();
    camcraft_session::Posted {
        machine: machine.to_string(),
        setup: setup.to_string(),
        fingerprint: fingerprint(&doc.job, of, &doc.dir()).unwrap(),
        operations: operation_fingerprints(&doc.job, of.program).unwrap(),
        files: Vec::new(),
    }
}

/// `posted` recorded in `doc` as the app records it, its posting begun and
/// ended.
#[allow(clippy::unwrap_used)]
pub fn record(doc: &mut crate::document::Document, posted: &camcraft_session::Posted) {
    let ticket = doc.begin_writing(&(posted.machine.clone(), posted.setup.clone()));
    let writing = doc.writing(ticket).unwrap();
    doc.end_writing(ticket);
    doc.record_posted(&writing, posted);
}
