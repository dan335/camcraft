//! A run watched from outside it: stopped, from an operation on, and how far
//! each operation has got.
//!
//! Whoever starts a run holds its [`Control`]; each operation's work is given a
//! [`Watch`] on it, which it asks whether to stop as it goes, and tells how far
//! it has got. Stopping is from an operation on: one after an operation that is
//! being worked out can be stopped while that one goes on, since what comes
//! before an operation never depends on it. A stopped operation's work ends at
//! the next point it asks, and the run with it; everything made before it
//! stands.
//!
//! Work also shows its passes as it finds them ([`Watch::show`]), before they
//! are linked and cut: for whoever watches to draw while the rest is worked
//! out.
//!
//! A [`Watch`] by default watches nothing: it never stops, and what it is told
//! goes nowhere. So a strategy run on its own, as the tests and the command
//! line run them, behaves as it always has.
//!
//! A run also times its stages (decision 0126): the run's own on its
//! [`Control::timer`], and each operation's, its strategy's among them, on the
//! [`Timer`] its watch carries ([`Watch::timer`]). What they took is read
//! back from the control once the run is over ([`Control::timings`]), and
//! changes nothing the run makes.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use camcraft_geom::timer::{StageTime, Timer};
use glam::DVec3;

/// How finely how far an operation has got is kept: in ten-thousandths, the
/// whole being this many.
const WHOLE: u32 = 10_000;

/// [`WHOLE`], to scale by.
const SHARES: f64 = WHOLE as f64;

/// `done` of `of` equal pieces of work, as a share of it from 0 to 1: what a
/// piece adds as it is done ([`Watch::add`]), or how far a count has got
/// ([`Watch::report`]). Of none, all of it.
pub fn share(done: usize, of: usize) -> f64 {
    if of == 0 {
        return 1.0;
    }
    // Counts of pieces of work are far below where an f64 loses whole numbers.
    #[allow(clippy::cast_precision_loss)]
    let (done, of) = (done as f64, of as f64);
    (done / of).clamp(0.0, 1.0)
}

/// What a [`Control`] and its watches share.
#[derive(Debug)]
struct Shared {
    /// The first operation not to be made: every one from it on stops. Past
    /// every operation while none is to stop.
    stop_from: AtomicUsize,
    /// How far each operation has got, in [`SHARES`], by its place.
    done: Vec<AtomicU32>,
    /// The passes each operation's work has shown so far, by its place, in the
    /// order shown.
    shown: Vec<Mutex<Vec<Vec<DVec3>>>>,
    /// Whether each operation is to read what of the tool is in material
    /// along its path as it is cut ([`Control::read_chips`]).
    chips: AtomicBool,
    /// Whether the material is simulated on a coarser grid
    /// ([`Control::simulate_coarsely`]).
    coarse: AtomicBool,
    /// Whether every stage of each operation's work is given all of its
    /// settings, rather than its view of them ([`Control::see_whole`]).
    #[cfg(test)]
    whole: AtomicBool,
    /// The run's own stages, timed.
    run: Timer,
    /// Each operation's stages, timed, by its place.
    timers: Vec<Timer>,
}

/// A run, as whoever started it holds it: to stop it, and to see how far each
/// operation has got.
#[derive(Debug, Clone)]
pub struct Control {
    shared: Arc<Shared>,
}

impl Control {
    /// A control for a run of `operations` operations, none stopped.
    pub fn new(operations: usize) -> Self {
        Self {
            shared: Arc::new(Shared {
                stop_from: AtomicUsize::new(usize::MAX),
                done: (0..operations).map(|_| AtomicU32::new(0)).collect(),
                shown: (0..operations).map(|_| Mutex::new(Vec::new())).collect(),
                chips: AtomicBool::new(false),
                coarse: AtomicBool::new(false),
                #[cfg(test)]
                whole: AtomicBool::new(false),
                run: Timer::new(),
                timers: (0..operations).map(|_| Timer::new()).collect(),
            }),
        }
    }

    /// What the run's own stages are timed on: laying out, the stock, the
    /// setup's end and what is read off the run.
    pub fn timer(&self) -> &Timer {
        &self.shared.run
    }

    /// What each stage of the run has taken so far: the run's own, and each
    /// operation's by its place.
    pub fn timings(&self) -> Timings {
        Timings {
            run: self.shared.run.stages(),
            operations: self.shared.timers.iter().map(Timer::stages).collect(),
        }
    }

    /// Stop operation `op` and every one after it; the ones before go on. Asked
    /// again, it stops from the earlier of the two.
    pub fn stop_from(&self, op: usize) {
        self.shared.stop_from.fetch_min(op, Ordering::Relaxed);
    }

    /// Ask each operation cut from here on to read, as its path is cut into
    /// the material, what of the tool is in material along it: what the chip
    /// each tooth takes is worked out from ([`crate::load`]). It adds to the
    /// time a run takes, a tenth to a half on the jobs measured
    /// ([decision 0054]), so a run reads it only when asked: the app asks on
    /// every run, for what playback shows of it ([decision 0056]), the
    /// command line with `--chips`. It changes nothing the run makes.
    ///
    /// [decision 0054]: ../../../docs/decisions/0054-the-chip-a-tooth-takes.md
    /// [decision 0056]: ../../../docs/decisions/0056-what-the-tool-did-in-the-app.md
    pub fn read_chips(&self) {
        self.shared.chips.store(true, Ordering::Relaxed);
    }

    /// Simulate the material on a grid three times as coarse as the job
    /// asks for. For tests alone, never for a program that is to be cut: a
    /// small stock is given two million cells however simple its job, and a
    /// test that holds two runs of a small case the same, each run dozens of
    /// times, holds as much on fewer. Two runs are held the same only where
    /// both ask it or neither does.
    pub fn simulate_coarsely(&self) {
        self.shared.coarse.store(true, Ordering::Relaxed);
    }

    /// Whether the material is simulated on a coarser grid
    /// ([`Control::simulate_coarsely`]).
    pub(crate) fn simulates_coarsely(&self) -> bool {
        self.shared.coarse.load(Ordering::Relaxed)
    }

    /// Give every stage of each operation's work all of the operation's
    /// settings, rather than its view of them
    /// ([`Resolved::seen_by`](crate::job::Resolved::seen_by)): for a test
    /// that no stage reads what its view leaves out, whose program must then
    /// be the very program the views make.
    #[cfg(test)]
    pub(crate) fn see_whole(&self) {
        self.shared.whole.store(true, Ordering::Relaxed);
    }

    /// Whether every stage is given all of each operation's settings
    /// ([`Control::see_whole`]).
    #[cfg(test)]
    pub(crate) fn sees_whole(&self) -> bool {
        self.shared.whole.load(Ordering::Relaxed)
    }

    /// Stop the whole run.
    pub fn stop(&self) {
        self.stop_from(0);
    }

    /// The first operation stopped, if any is.
    pub fn stopped_from(&self) -> Option<usize> {
        let from = self.shared.stop_from.load(Ordering::Relaxed);
        (from != usize::MAX).then_some(from)
    }

    /// How far operation `op` has got, from 0 to 1, as its work has said: 0
    /// for one that has said nothing.
    pub fn done(&self, op: usize) -> f64 {
        self.shared
            .done
            .get(op)
            .map_or(0.0, |d| f64::from(d.load(Ordering::Relaxed)) / SHARES)
    }

    /// The passes operation `op`'s work has shown after its first `seen`, as
    /// many as there are: for whoever draws them to take what is new.
    pub fn shown_since(&self, op: usize, seen: usize) -> Vec<Vec<DVec3>> {
        self.shared.shown.get(op).map_or_else(Vec::new, |shown| {
            let shown = shown.lock().unwrap_or_else(PoisonError::into_inner);
            shown.get(seen..).map_or_else(Vec::new, <[_]>::to_vec)
        })
    }

    /// Let go of the passes operation `op`'s work showed: it is made, and what
    /// it made is drawn instead.
    pub fn forget_shown(&self, op: usize) {
        if let Some(shown) = self.shared.shown.get(op) {
            let mut shown = shown.lock().unwrap_or_else(PoisonError::into_inner);
            *shown = Vec::new();
        }
    }

    /// The watch operation `op`'s work is given.
    pub fn watch(&self, op: usize) -> Watch {
        Watch {
            shared: Some(Arc::clone(&self.shared)),
            op,
            from: 0.0,
            span: 1.0,
            timer: self.shared.timers.get(op).cloned().unwrap_or_default(),
        }
    }
}

/// What each stage of a run took ([`Control::timings`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Timings {
    /// The run's own stages, in the order first started.
    pub run: Vec<StageTime>,
    /// Each operation's stages, by its place as listed, each in the order
    /// first started: none for one not worked out or cut.
    pub operations: Vec<Vec<StageTime>>,
}

/// Operation work found it was to stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("stopped")]
pub struct Stopped;

/// What one operation's work is given of its run's [`Control`]: whether to
/// stop, and where to say how far it has got. By default it watches nothing.
#[derive(Debug, Clone)]
pub struct Watch {
    shared: Option<Arc<Shared>>,
    op: usize,
    /// The share of the operation this watch's work starts at, and how much
    /// of it it is: a part of the work told how far it has got through itself
    /// says how far the operation has.
    from: f64,
    span: f64,
    /// What its work's stages are timed on: the operation's timer, or
    /// nothing.
    timer: Timer,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            shared: None,
            op: 0,
            from: 0.0,
            span: 1.0,
            timer: Timer::default(),
        }
    }
}

impl PartialEq for Watch {
    /// Every watch is the same as far as what is made goes: it decides whether
    /// the work goes on, never what it makes. So parameters holding one compare
    /// by what they make.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Watch {
    /// What its work's stages are timed on: nothing, for a watch on nothing.
    pub fn timer(&self) -> &Timer {
        &self.timer
    }

    /// The same watch, the stages of its work named within `stage`.
    #[must_use]
    pub fn within(&self, stage: &str) -> Self {
        Self {
            timer: self.timer.within(stage),
            ..self.clone()
        }
    }

    /// Whether its operation is to read what of the tool is in material as
    /// it is cut ([`Control::read_chips`]): never, for a watch on nothing.
    pub fn reads_chips(&self) -> bool {
        self.shared
            .as_ref()
            .is_some_and(|s| s.chips.load(Ordering::Relaxed))
    }

    /// Whether the work is to stop.
    pub fn stopped(&self) -> bool {
        self.shared
            .as_ref()
            .is_some_and(|s| s.stop_from.load(Ordering::Relaxed) <= self.op)
    }

    /// `Err(Stopped)` once the work is to stop: for `?` in its loops.
    pub fn check(&self) -> Result<(), Stopped> {
        if self.stopped() { Err(Stopped) } else { Ok(()) }
    }

    /// The work has got `share` of the way through, from 0 to 1. How far the
    /// operation has got only goes up, so a part told out of turn is no step
    /// back.
    pub fn report(&self, share: f64) {
        let Some(shared) = &self.shared else {
            return;
        };
        let Some(done) = shared.done.get(self.op) else {
            return;
        };
        let at = (self.from + self.span * share.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        // Within 0 and the whole, so it fits.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at = (at * SHARES).round() as u32;
        done.fetch_max(at, Ordering::Relaxed);
    }

    /// Another `share` of this work is done, from 0 to 1, on top of what is: for
    /// work in pieces done at once, each adding its own as it finishes. It
    /// never takes the operation past done.
    pub fn add(&self, share: f64) {
        let Some(done) = self.shared.as_ref().and_then(|s| s.done.get(self.op)) else {
            return;
        };
        // Within the whole, so it fits.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let by = (self.span * share.clamp(0.0, 1.0) * SHARES).round() as u32;
        let _ = done.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |d| {
            Some(d.saturating_add(by).min(WHOLE))
        });
    }

    /// Whether anyone watches what this work shows ([`Watch::show`]): where no
    /// one does, the passes to show need not be made.
    pub fn showing(&self) -> bool {
        self.shared.is_some()
    }

    /// Show `passes`, each a line of points on the part, as this work has found
    /// them: what it will cut, before it is linked.
    pub fn show(&self, passes: impl IntoIterator<Item = Vec<DVec3>>) {
        let Some(shown) = self.shared.as_ref().and_then(|s| s.shown.get(self.op)) else {
            return;
        };
        let passes: Vec<Vec<DVec3>> = passes.into_iter().filter(|p| p.len() >= 2).collect();
        if passes.is_empty() {
            return;
        }
        shown
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(passes);
    }

    /// The part of this work from `from` to `to` of the way through it, as a
    /// watch of its own: its work's 0 to 1 is this one's `from` to `to`.
    #[must_use]
    pub fn part(&self, from: f64, to: f64) -> Self {
        let (from, to) = (from.clamp(0.0, 1.0), to.clamp(0.0, 1.0));
        Self {
            shared: self.shared.clone(),
            op: self.op,
            from: self.from + self.span * from,
            span: self.span * (to - from).max(0.0),
            timer: self.timer.clone(),
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn a_default_watch_never_stops_and_reports_nowhere() {
        let w = Watch::default();
        assert!(!w.stopped());
        w.report(0.5);
        assert_eq!(w.check(), Ok(()));
    }

    #[test]
    fn stopping_from_an_operation_leaves_the_ones_before_going() {
        let c = Control::new(3);
        c.stop_from(1);
        assert!(!c.watch(0).stopped());
        assert!(c.watch(1).stopped() && c.watch(2).stopped());
        // From the earlier of two asked.
        c.stop_from(2);
        assert_eq!(c.stopped_from(), Some(1));
        c.stop();
        assert!(c.watch(0).stopped());
    }

    #[test]
    fn a_part_reports_its_share_of_the_whole_and_never_back() {
        let c = Control::new(1);
        let w = c.watch(0);
        w.part(0.5, 1.0).report(0.5);
        assert_eq!(c.done(0), 0.75);
        w.part(0.0, 0.5).report(1.0);
        assert_eq!(c.done(0), 0.75, "no step back");
        w.report(1.0);
        assert_eq!(c.done(0), 1.0);
    }

    #[test]
    fn what_is_shown_is_taken_as_it_comes_and_let_go_once_made() {
        let c = Control::new(2);
        let w = c.watch(1);
        assert!(w.showing() && !Watch::default().showing());
        let line = |x: f64| vec![DVec3::new(x, 0.0, 0.0), DVec3::new(x, 1.0, 0.0)];
        w.show([line(0.0), vec![DVec3::ZERO]]);
        w.part(0.5, 1.0).show([line(1.0)]);
        assert_eq!(
            c.shown_since(1, 0),
            [line(0.0), line(1.0)],
            "a point is no pass"
        );
        assert_eq!(c.shown_since(1, 1), [line(1.0)]);
        assert!(c.shown_since(0, 0).is_empty());
        c.forget_shown(1);
        assert!(c.shown_since(1, 0).is_empty());
        Watch::default().show([line(2.0)]);
    }

    #[test]
    fn a_share_is_done_of_of_and_of_none_is_all() {
        assert_eq!(share(1, 4), 0.25);
        assert_eq!(share(5, 4), 1.0);
        assert_eq!(share(0, 0), 1.0);
    }

    #[test]
    fn each_operation_is_timed_on_its_own_and_a_default_watch_on_nothing() {
        let c = Control::new(2);
        c.watch(1)
            .part(0.5, 1.0)
            .within("plan")
            .timer()
            .time("passes", || ());
        c.timer().time("stock", || ());
        Watch::default().timer().time("lost", || ());
        let t = c.timings();
        let names = |s: &[StageTime]| s.iter().map(|s| s.stage.clone()).collect::<Vec<_>>();
        assert_eq!(names(&t.run), ["stock"]);
        assert!(t.operations.first().is_some_and(Vec::is_empty));
        assert_eq!(
            t.operations.get(1).map(|s| names(s)),
            Some(vec!["plan/passes".into()])
        );
    }

    #[test]
    fn pieces_done_at_once_add_up_to_no_more_than_the_whole() {
        let c = Control::new(1);
        let w = c.watch(0).part(0.0, 0.5);
        w.add(0.5);
        w.add(0.5);
        assert_eq!(c.done(0), 0.5);
        c.watch(0).add(0.75);
        assert_eq!(c.done(0), 1.0);
    }
}
