//! The threads a run works on: how many, given to it, never taken from the
//! process.
//!
//! Every piece of parallel work in a run happens in the pool it is given,
//! each operation's included ([`run_prepared_planned`]): a run asked for one
//! thread works on one, and one asked for eight on eight, whatever else the
//! process has set up. Only the pool for runs given none ([`Threads::all`])
//! reads `RAYON_NUM_THREADS`. The output is the same either way (decision 0043);
//! this is what lets a test show it.
//!
//! [`run_prepared_planned`]: camcraft_core::run::run_prepared_planned

use std::num::NonZeroUsize;
use std::sync::{Arc, OnceLock};

/// A pool of threads for runs to work on. Cloning it shares the pool.
#[derive(Clone)]
pub struct Threads {
    pool: Arc<rayon::ThreadPool>,
}

/// Threads that could not be started.
#[derive(Debug, thiserror::Error)]
pub enum ThreadsError {
    /// Asked for none.
    #[error("a run needs at least one thread")]
    None,
    /// The operating system would not start them.
    #[error("could not start {count} threads: {source}")]
    Start {
        /// How many were asked for.
        count: usize,
        /// Why not.
        source: rayon::ThreadPoolBuildError,
    },
}

impl Threads {
    /// A pool of its own, of exactly `count` threads.
    pub fn new(count: usize) -> Result<Self, ThreadsError> {
        // Rayon reads 0 as "as many as the environment says": never what is
        // meant here.
        if count == 0 {
            return Err(ThreadsError::None);
        }
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(count)
            .thread_name(|i| format!("camcraft-{i}"))
            .build()
            .map_err(|source| ThreadsError::Start { count, source })?;
        Ok(Self {
            pool: Arc::new(pool),
        })
    }

    /// One pool shared by every run that is not given threads of its own:
    /// started when first asked for, and kept.
    ///
    /// It has as many threads as `RAYON_NUM_THREADS` says, where that is set
    /// to a number above zero, as Rayon's own pool would; otherwise one for
    /// every core the machine has ([`std::thread::available_parallelism`]).
    /// The variable is read here and only here, once, when the pool is
    /// started, so a machine whose builds and tests are held to so many
    /// threads holds its runs to them too; on Windows the count of cores does
    /// not see a process's affinity mask, so nothing else would.
    /// [`Threads::new`] ignores it. The output is the same however many.
    pub fn all() -> Result<Self, ThreadsError> {
        static ALL: OnceLock<Threads> = OnceLock::new();
        if let Some(all) = ALL.get() {
            return Ok(all.clone());
        }
        let asked = std::env::var("RAYON_NUM_THREADS")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|&n| n > 0);
        let count = asked
            .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, NonZeroUsize::get));
        let made = Self::new(count)?;
        // Asked for at once from two threads, both are started and one kept.
        Ok(ALL.get_or_init(|| made).clone())
    }

    /// How many threads it has.
    pub fn count(&self) -> usize {
        self.pool.current_num_threads()
    }

    /// `work`, done on these threads, and everything it does in parallel
    /// with them; the caller waits for it.
    pub fn install<R: Send>(&self, work: impl FnOnce() -> R + Send) -> R {
        self.pool.install(work)
    }

    /// Whether this is one of these threads.
    pub(crate) fn is_current(&self) -> bool {
        self.pool.current_thread_index().is_some()
    }

    /// `body`, on this thread, with what it starts in `scope` done on these
    /// threads; it returns once `body` and all it started are done.
    pub(crate) fn scope<'s, R>(&self, body: impl FnOnce(&rayon::Scope<'s>) -> R) -> R {
        self.pool.in_place_scope(body)
    }
}

impl std::fmt::Debug for Threads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Threads")
            .field("count", &self.count())
            .finish()
    }
}

/// `work`'s answer on one thread, which must be its answer on eight: each
/// asked for inside its pool and held to have been worked out on as many as
/// were asked for. For the tests that hold camcraft's output the same on any
/// number of threads.
#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) fn same_on_one_and_eight<R: PartialEq + std::fmt::Debug + Send>(
    work: impl Fn() -> R + Sync,
) -> R {
    let on = |count: usize| {
        Threads::new(count).unwrap().install(|| {
            assert_eq!(
                rayon::current_num_threads(),
                count,
                "worked on the wrong pool"
            );
            work()
        })
    };
    let one = on(1);
    assert_eq!(one, on(8), "one thread and eight disagree");
    one
}
