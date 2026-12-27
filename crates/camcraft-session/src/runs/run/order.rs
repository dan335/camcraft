//! Running several setups of a job, each for every machine it is cut on, in
//! the order they must run: a setup that starts from what another left runs
//! after it ([`Job::run_order`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use camcraft_job::{Job, JobError};
use camcraft_toolpath::control::Control;
use camcraft_toolpath::threads::Threads;

use super::{LaidOut, Ran, run_setup_from, start_machine};
use crate::runs::stage::{self, SetupKeys};
use crate::runs::store::Store;
use crate::{Models, SessionError};

/// One run of a setup: the setup, by its place in the job, and the machine
/// it was generated for, by name, or none; and the run.
pub type SetupRun = ((usize, Option<String>), Ran);

/// Setups `wanted` of `job`, each run for every machine `machines` gives
/// it, with its models, on `threads`, each run's control told what `asks`
/// asks of it, as that what each operation's tool meets is read
/// ([`Control::read_chips`]); and before them every setup they start from
/// ([`Job::starts`]), each run for the machines [`start_machine`] gives for
/// those of the setups that start from it. Each setup runs once for each of
/// its machines, in the order setups must run in ([`Job::run_order`]), and
/// `told` is told each run as it is done. A setup that only another starts
/// from is run, but is not among `wanted`, for its caller to leave unposted.
///
/// Each run keeps, links again or works out each operation as `store` says
/// ([`crate::runs::store::SetupStore::plans`]), and is kept in it: a setup run for
/// a second machine takes from its first machine's run every operation the
/// machine cannot change, and the passes of every one whose passes it cannot
/// change. One that starts from what others left also takes its first
/// machine's setup made ready, and with it the material carried into it, so what it
/// keeps is put back where it starts from the same material.
pub fn run_setups(
    job: &Job,
    wanted: &[usize],
    machines: &dyn Fn(usize) -> Vec<Option<String>>,
    models: &Models<'_>,
    (threads, asks): (&Threads, &dyn Fn(&Control)),
    store: &mut Store,
    told: &mut dyn FnMut(&Ran),
) -> Result<Vec<SetupRun>, SessionError> {
    let order = job.run_order(wanted)?;
    // A setup that starts from one with nothing to generate is refused
    // before anything runs.
    for &i in &order {
        job.check_starts_generate(i)?;
    }
    // The machines each setup is run for: its own, where it is wanted, and
    // those the setups that start from it need, the later first.
    let mut needs: BTreeMap<usize, Vec<Option<String>>> = BTreeMap::new();
    fn need(needs: &mut BTreeMap<usize, Vec<Option<String>>>, i: usize, m: Option<String>) {
        let these = needs.entry(i).or_default();
        if !these.contains(&m) {
            these.push(m);
        }
    }
    for &i in wanted {
        for m in machines(i) {
            need(&mut needs, i, m);
        }
    }
    for &i in order.iter().rev() {
        let these = needs.get(&i).cloned().unwrap_or_default();
        for earlier in job.starts(i)? {
            for m in &these {
                let m = start_machine(job, earlier, m.as_deref()).map(str::to_string);
                need(&mut needs, earlier, m);
            }
        }
    }

    let mut runs: Vec<SetupRun> = Vec::new();
    for &i in &order {
        let setup = job.setups.get(i).ok_or(JobError::NoSetups)?;
        let starts = job.starts(i)?;
        let these = needs
            .get(&i)
            .cloned()
            .unwrap_or_else(|| vec![job.first_machine(i).map(str::to_string)]);
        // Its run for its first machine, by its place among the runs.
        let mut first: Option<usize> = None;
        for m in these {
            let ran = {
                // The run of the setup `earlier` it starts from that a run
                // for machine `m` starts from, made already.
                let start_run = |earlier: usize, m: Option<&str>| {
                    let em = start_machine(job, earlier, m);
                    runs.iter()
                        .find(|((j, n), _)| *j == earlier && n.as_deref() == em)
                        .map(|(_, ran)| ran)
                };
                let from: Vec<&Ran> = starts
                    .iter()
                    .filter_map(|&e| start_run(e, m.as_deref()))
                    .collect();
                // The keys of the setup now, for a machine, from the runs
                // a run of it for that machine starts from.
                let now = |machine: Option<&str>| -> Option<Arc<SetupKeys>> {
                    let starts: Vec<&SetupKeys> = starts
                        .iter()
                        .map(|&e| start_run(e, machine).map(|r| &r.keys))
                        .collect::<Option<_>>()?;
                    stage::keys(job, i, machine, models, &starts).map(Arc::new)
                };
                let plans = store.setup_mut(&setup.name).plans(
                    setup.operations.len(),
                    m.as_deref(),
                    None,
                    &now,
                );
                let first = first.and_then(|k| runs.get(k)).map(|(_, ran)| ran);
                let laid_out = match first {
                    Some(f) if !starts.is_empty() => LaidOut::Prepared(Arc::clone(&f.prepared)),
                    _ => LaidOut::Nothing,
                };
                let control = Control::new(setup.operations.len());
                asks(&control);
                run_setup_from(
                    job,
                    (i, m.as_deref()),
                    models,
                    &plans,
                    (laid_out, &from),
                    &control,
                    threads,
                    &mut |_| {},
                )?
            };
            told(&ran);
            store
                .setup_mut(&setup.name)
                .keep(&Arc::new(ran.keys.clone()), &ran.result);
            first.get_or_insert(runs.len());
            runs.push(((i, m), ran));
        }
    }
    Ok(runs)
}
