//! Where a run's time goes: the wall time of each named stage of a piece of
//! work, and, where a stage's work is spread over several threads, the time
//! those threads spent on it summed (decision 0126).
//!
//! A [`Timer`] is a book of stages, shared by whoever holds a clone of it. A
//! stage is named by a path, its parts joined by `/`: `plan/passes/solve` is
//! within `plan/passes`, which is within `plan`. [`Timer::within`] gives a
//! timer whose stages are named within one of its own.
//!
//! - [`Timer::start`] times a stage from now until the [`Span`] it gives is
//!   dropped: its wall time. Started on the thread that waits for the stage,
//!   never inside work spread over threads, or the walls of its pieces add up
//!   to more than the stage took.
//! - [`Span::busy`] times one piece of a stage's work, on whatever thread it
//!   runs: what the pieces took, summed, is the stage's thread time, and that
//!   over its wall time is how many threads were kept busy on it.
//! - [`Timer::meter`] gives a [`Meter`] for many short calls of one kind, on
//!   any thread: their time summed, and how many there were. A [`Clock`]
//!   sums them on one thread first, for calls too short and many to touch
//!   memory every thread shares each time, and [`Pieces`] sums a thread's
//!   share of a stage's pieces, for rayon's `map_init` and its like, and adds
//!   them when it is dropped.
//!
//! A timer by default times nothing ([`Timer::default`]): it reads no clock
//! and keeps nothing, so work run with one costs what it always did.
//! Nothing it keeps is ever read by the work it times: a stage's time changes
//! nothing that is made.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// What one stage has added up to, in nanoseconds and counts.
#[derive(Debug, Default)]
struct Tally {
    /// Its wall time, over every time it was started.
    wall: AtomicU64,
    /// How many times it was started.
    started: AtomicU64,
    /// The time its pieces or calls took, summed over every thread.
    busy: AtomicU64,
    /// How many pieces or calls were timed.
    pieces: AtomicU64,
}

/// Nanoseconds in `d`, as far as they fit.
fn nanos(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

impl Tally {
    fn add_wall(&self, d: Duration) {
        self.wall.fetch_add(nanos(d), Ordering::Relaxed);
        self.started.fetch_add(1, Ordering::Relaxed);
    }

    fn add_busy(&self, nanos: u64, pieces: u64) {
        self.busy.fetch_add(nanos, Ordering::Relaxed);
        self.pieces.fetch_add(pieces, Ordering::Relaxed);
    }
}

/// Every stage a timer has been told of, in the order first named.
#[derive(Debug, Default)]
struct Book {
    stages: Mutex<Vec<(String, Arc<Tally>)>>,
}

impl Book {
    /// The tally of the stage `name`, added where it is new.
    fn tally(&self, name: String) -> Arc<Tally> {
        let mut stages = self.stages.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, t)) = stages.iter().find(|(n, _)| *n == name) {
            return Arc::clone(t);
        }
        let t = Arc::new(Tally::default());
        stages.push((name, Arc::clone(&t)));
        t
    }
}

/// A book of stages and what each took, shared by its clones; or, by
/// default, nothing.
#[derive(Debug, Clone, Default)]
pub struct Timer {
    book: Option<Arc<Book>>,
    /// What its stages are named within, ending in `/`; empty at the top.
    within: String,
}

impl Timer {
    /// A timer that keeps what each stage took.
    pub fn new() -> Self {
        Self {
            book: Some(Arc::new(Book::default())),
            within: String::new(),
        }
    }

    /// Whether it keeps anything: a default timer does not.
    pub fn is_on(&self) -> bool {
        self.book.is_some()
    }

    /// A timer on the same book whose stages are named within `stage`.
    #[must_use]
    pub fn within(&self, stage: &str) -> Self {
        Self {
            book: self.book.clone(),
            within: format!("{}{stage}/", self.within),
        }
    }

    fn tally(&self, stage: &str) -> Option<Arc<Tally>> {
        self.book
            .as_ref()
            .map(|b| b.tally(format!("{}{stage}", self.within)))
    }

    /// Stage `stage` timed from now until the span is dropped.
    pub fn start(&self, stage: &str) -> Span {
        let tally = self.tally(stage);
        Span {
            began: tally.as_ref().map(|_| Instant::now()),
            tally,
        }
    }

    /// `work`, done now, timed as stage `stage`.
    pub fn time<R>(&self, stage: &str, work: impl FnOnce() -> R) -> R {
        let _span = self.start(stage);
        work()
    }

    /// A meter for the calls of stage `stage`, each timed on its own: the
    /// stage is named when its first calls are added, so it takes its place
    /// among the others then.
    pub fn meter(&self, stage: &str) -> Meter {
        Meter {
            book: self.book.clone(),
            stage: format!("{}{stage}", self.within),
            tally: OnceLock::new(),
        }
    }

    /// Every stage of its book that was timed, with what each has taken so
    /// far, each after the stage it is within and before the next beside
    /// it, those beside one another in the order first named: none for a
    /// timer that keeps nothing.
    pub fn stages(&self) -> Vec<StageTime> {
        let Some(book) = &self.book else {
            return Vec::new();
        };
        let stages = book.stages.lock().unwrap_or_else(PoisonError::into_inner);
        let mut timed: Vec<StageTime> = stages
            .iter()
            .map(|(name, t)| {
                let started = t.started.load(Ordering::Relaxed);
                let pieces = t.pieces.load(Ordering::Relaxed);
                StageTime {
                    stage: name.clone(),
                    wall: (started > 0)
                        .then(|| Duration::from_nanos(t.wall.load(Ordering::Relaxed))),
                    started,
                    busy: (pieces > 0)
                        .then(|| Duration::from_nanos(t.busy.load(Ordering::Relaxed))),
                    pieces,
                }
            })
            .filter(|s| s.started > 0 || s.pieces > 0)
            .collect();
        drop(stages);
        // Each stage by where its path's parts were first named: a part
        // that is no stage of its own by the first stage named within it.
        let first = |path: &str| {
            let within = format!("{path}/");
            timed
                .iter()
                .position(|s| s.stage == path || s.stage.starts_with(&within))
                .unwrap_or(usize::MAX)
        };
        let keys: Vec<Vec<usize>> = timed
            .iter()
            .map(|s| {
                let mut end = 0;
                s.stage
                    .split('/')
                    .map(|part| {
                        end += part.len();
                        let key = first(s.stage.get(..end).unwrap_or_default());
                        end += 1;
                        key
                    })
                    .collect()
            })
            .collect();
        let mut order: Vec<usize> = (0..timed.len()).collect();
        order.sort_by(|&a, &b| keys.get(a).cmp(&keys.get(b)));
        let mut slots: Vec<Option<StageTime>> = timed.drain(..).map(Some).collect();
        order
            .into_iter()
            .filter_map(|i| slots.get_mut(i).and_then(Option::take))
            .collect()
    }
}

/// A stage being timed: its wall time is added when it is dropped.
#[derive(Debug)]
#[must_use = "a span times its stage until it is dropped"]
pub struct Span {
    tally: Option<Arc<Tally>>,
    began: Option<Instant>,
}

impl Span {
    /// `work`, one piece of the stage, timed on the thread it runs on: what
    /// its pieces take is summed as the stage's thread time.
    pub fn busy<R>(&self, work: impl FnOnce() -> R) -> R {
        let Some(tally) = &self.tally else {
            return work();
        };
        let began = Instant::now();
        let r = work();
        tally.add_busy(nanos(began.elapsed()), 1);
        r
    }

    /// The pieces timed on one thread by `clock`, added to the stage's.
    pub fn add(&self, clock: Clock) {
        if let Some(tally) = &self.tally {
            tally.add_busy(clock.nanos, clock.count);
        }
    }

    /// Pieces of the stage to be timed on one thread, added to the stage's
    /// when they are dropped.
    pub fn pieces(&self) -> Pieces<'_> {
        Pieces {
            tally: self.tally.as_deref(),
            clock: Clock::default(),
        }
    }

    /// Ended now, rather than when it goes out of scope.
    pub fn end(self) {}
}

impl Drop for Span {
    fn drop(&mut self) {
        if let (Some(tally), Some(began)) = (&self.tally, self.began) {
            tally.add_wall(began.elapsed());
        }
    }
}

/// The calls of one stage, each timed where it is made, on any thread.
#[derive(Debug, Clone, Default)]
pub struct Meter {
    book: Option<Arc<Book>>,
    stage: String,
    /// The stage's tally, once its first calls are added.
    tally: OnceLock<Arc<Tally>>,
}

impl Meter {
    /// Whether it keeps anything.
    pub fn is_on(&self) -> bool {
        self.book.is_some()
    }

    /// The stage's tally, named in the book the first time it is asked.
    fn tally(&self) -> Option<&Tally> {
        let book = self.book.as_ref()?;
        Some(self.tally.get_or_init(|| book.tally(self.stage.clone())))
    }

    /// `work`, one call, timed.
    pub fn time<R>(&self, work: impl FnOnce() -> R) -> R {
        if self.book.is_none() {
            return work();
        }
        let began = Instant::now();
        let r = work();
        if let Some(tally) = self.tally() {
            tally.add_busy(nanos(began.elapsed()), 1);
        }
        r
    }

    /// The calls `clock` timed on one thread, added: none, where it holds
    /// none.
    pub fn add(&self, clock: Clock) {
        if clock.count == 0 {
            return;
        }
        if let Some(tally) = self.tally() {
            tally.add_busy(clock.nanos, clock.count);
        }
    }

    /// Calls to be timed on one thread, added when they are dropped.
    pub fn pieces(&self) -> Pieces<'_> {
        Pieces {
            tally: self.tally(),
            clock: Clock::default(),
        }
    }
}

/// Pieces of a stage, or calls of a meter, timed on one thread and added to
/// it when dropped ([`Span::pieces`], [`Meter::pieces`]).
#[derive(Debug)]
pub struct Pieces<'a> {
    tally: Option<&'a Tally>,
    clock: Clock,
}

impl Pieces<'_> {
    /// `work`, one piece, timed: no clock is read where nothing is kept.
    pub fn time<R>(&mut self, work: impl FnOnce() -> R) -> R {
        if self.tally.is_none() {
            return work();
        }
        self.clock.time(work)
    }
}

impl Drop for Pieces<'_> {
    fn drop(&mut self) {
        if let Some(tally) = self.tally {
            tally.add_busy(self.clock.nanos, self.clock.count);
        }
    }
}

/// Calls timed on one thread and summed there, for a [`Meter`] or a
/// [`Span`] to be given at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Clock {
    nanos: u64,
    count: u64,
}

impl Clock {
    /// One call that began at `began` and ends now, added.
    pub fn since(&mut self, began: Instant) {
        self.nanos = self.nanos.saturating_add(nanos(began.elapsed()));
        self.count += 1;
    }

    /// `work`, one call, timed and added.
    pub fn time<R>(&mut self, work: impl FnOnce() -> R) -> R {
        let began = Instant::now();
        let r = work();
        self.since(began);
        r
    }

    /// How many calls it holds.
    pub fn count(&self) -> u64 {
        self.count
    }
}

impl std::ops::AddAssign for Clock {
    fn add_assign(&mut self, other: Self) {
        self.nanos = self.nanos.saturating_add(other.nanos);
        self.count += other.count;
    }
}

/// What one stage took ([`Timer::stages`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageTime {
    /// Its name, its parts joined by `/`.
    pub stage: String,
    /// Its wall time, over every time it was started: none for a stage only
    /// metered.
    pub wall: Option<Duration>,
    /// How many times it was started.
    pub started: u64,
    /// The time its pieces or calls took, summed over every thread: none
    /// where none were timed.
    pub busy: Option<Duration>,
    /// How many pieces or calls were timed.
    pub pieces: u64,
}

impl StageTime {
    /// What it is ranked by among the stages of one piece of work: its wall
    /// time, or its thread time where it was only metered.
    pub fn weight(&self) -> Duration {
        self.wall.or(self.busy).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
