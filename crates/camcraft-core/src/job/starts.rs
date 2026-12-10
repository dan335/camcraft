//! Which setup's material a setup starts from ([`Setup::starts_from`]), and
//! so the order setups must run in.
//!
//! A setup that names another starts from what that setup left of their
//! stocks, so the one it names runs first, wherever the file lists it, and it
//! may start from another in turn: a chain. A chain that comes back round, or
//! names a setup the job does not have, or two setups of it that use
//! different stocks, is refused ([decision 0079]).
//!
//! [decision 0079]: ../../../../docs/decisions/0079-material-beneath-the-top.md

use super::{Job, JobError, Setup};

impl Job {
    /// The setups setup `index` starts from, by their place, in the order
    /// they run: the first starts from fresh blocks, and the one it names
    /// itself is last. Empty for one that starts from fresh blocks. An index
    /// past the end is [`JobError::NoSetups`]; a name the job does not have,
    /// [`JobError::UnknownStart`]; a chain that comes back round,
    /// [`JobError::StartLoop`].
    pub fn starts(&self, index: usize) -> Result<Vec<usize>, JobError> {
        let mut at = self.setups.get(index).ok_or(JobError::NoSetups)?;
        // This setup, then each it starts from, nearest first.
        let mut chain = vec![index];
        while let Some(from) = &at.starts_from {
            let Some(next) = self.setups.iter().position(|s| s.name == *from) else {
                return Err(JobError::UnknownStart {
                    setup: at.name.clone(),
                    from: from.clone(),
                });
            };
            if let Some(k) = chain.iter().position(|&i| i == next) {
                let setups = chain
                    .iter()
                    .skip(k)
                    .chain(std::iter::once(&next))
                    .filter_map(|&i| self.setups.get(i))
                    .map(|s| s.name.clone())
                    .collect();
                return Err(JobError::StartLoop { setups });
            }
            chain.push(next);
            at = self.setups.get(next).ok_or(JobError::NoSetups)?;
        }
        chain.remove(0);
        chain.reverse();
        Ok(chain)
    }

    /// The order to run setups `wanted` in, by their place: each of them and
    /// every setup they start from ([`starts`](Self::starts)), once, each
    /// after the one it starts from, and otherwise in the job's order.
    pub fn run_order(&self, wanted: &[usize]) -> Result<Vec<usize>, JobError> {
        // Each setup that runs, and the one it starts from.
        let mut runs: Vec<(usize, Option<usize>)> = Vec::new();
        for &i in wanted {
            let chain = self.starts(i)?;
            let mut from = None;
            for k in chain.into_iter().chain(std::iter::once(i)) {
                if !runs.iter().any(|&(r, _)| r == k) {
                    runs.push((k, from));
                }
                from = Some(k);
            }
        }
        runs.sort_unstable();
        let mut order: Vec<usize> = Vec::with_capacity(runs.len());
        while order.len() < runs.len() {
            // The first in the job's order not run yet whose start has run.
            let next = runs
                .iter()
                .find(|&&(i, from)| !order.contains(&i) && from.is_none_or(|f| order.contains(&f)));
            // Always one: every start of a setup that runs runs, and none is
            // round a loop, which `starts` refused.
            let Some(&(i, _)) = next else {
                break;
            };
            order.push(i);
        }
        Ok(order)
    }

    /// Check setup `index` can start where it says: from fresh blocks, or
    /// from a setup of the job, by a chain that does not come back round,
    /// each setup of which holds the same layouts, as many times each, as
    /// the one it starts from. The app asks it of each setup a setup might
    /// start from, to offer only those the job would take.
    pub fn check_starts(&self, index: usize) -> Result<(), JobError> {
        fn layouts(s: &Setup) -> Vec<&str> {
            let mut held: Vec<&str> = s.places.iter().map(|p| p.layout.as_str()).collect();
            held.sort_unstable();
            held
        }
        let mut later = self.setups.get(index).ok_or(JobError::NoSetups)?;
        for earlier in self
            .starts(index)?
            .iter()
            .rev()
            .filter_map(|&i| self.setups.get(i))
        {
            if layouts(earlier) != layouts(later) {
                return Err(JobError::StartOtherLayout {
                    setup: later.name.clone(),
                    from: earlier.name.clone(),
                });
            }
            later = earlier;
        }
        Ok(())
    }

    /// Check every setup setup `index` starts from ([`starts`](Self::starts))
    /// has something to generate: an operation turned on. One with none
    /// leaves nothing to start from, and a setup that starts from it is never
    /// run from fresh blocks in its place: it cannot be generated
    /// ([`JobError::StartHasNothing`], naming the nearest such). Not part of
    /// [`validate`](Self::validate): the job stands, and every other setup
    /// of it can be generated; a run asks it before anything is computed.
    pub fn check_starts_generate(&self, index: usize) -> Result<(), JobError> {
        let Some(setup) = self.setups.get(index) else {
            return Err(JobError::NoSetups);
        };
        let empty = self
            .starts(index)?
            .into_iter()
            .rev()
            .filter_map(|i| self.setups.get(i))
            .find(|s| !s.operations.iter().any(|o| o.enabled));
        match empty {
            Some(from) => Err(JobError::StartHasNothing {
                setup: setup.name.clone(),
                from: from.name.clone(),
            }),
            None => Ok(()),
        }
    }
}
