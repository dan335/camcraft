//! What a setup keeps that is not in the job: its last run, how it is laid out,
//! and how it is being looked at and played.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use camcraft_engine::run::Stage;
use camcraft_engine::setup::Prepared;
use camcraft_geom::contour::Region;
use camcraft_job::Job;
use camcraft_session::runs::stage::SetupKeys;
use camcraft_session::runs::store::renamed_keys;
use camcraft_session::{Ran, SetupStore};
use camcraft_toolpath::control::Control;
use camcraft_toolpath::keep::{Keep, Key};

use super::run::ShadowKey;
use super::{ModelKey, SlotOf, next_key};
use crate::from_run::live::LiveStock;
use crate::playback::transport::{Mark, marks};
use camcraft_view::camera::Camera;
use camcraft_view::scene::{Playhead, Scene};
use camcraft_view::stock::stock_view::ColorMode;
use camcraft_view::viewport::{Highlight, Outline, View};

/// A setup's last run, and what is drawn from it.
#[derive(Debug, Clone)]
pub struct RanSetup {
    /// The keys of what it was run from ([`camcraft_session::runs::stage`]), as
    /// the app made them when it was sent.
    pub keys: Arc<SetupKeys>,
    /// The job as it was run.
    pub job: Job,
    /// What running it produced.
    pub ran: Ran,
    /// Its toolpaths and cutters, for drawing.
    pub scene: Scene,
    /// Tells this scene's upload from any other.
    pub scene_key: u64,
    /// Where the checks found something and the steep descents, as the timeline
    /// marks them and playing stops at them ([`marks`]): found once, not every
    /// frame they are drawn.
    pub marks: Vec<(usize, Mark)>,
}

/// What a setup made ready was laid out from ([`Ready::laid_from`]): its key
/// ([`camcraft_session::runs::stage::ready`]), its models as loaded, and what the
/// run it stands on was read from, where it starts from another.
pub(super) type LaidFrom = (Key, Vec<(SlotOf, ModelKey)>, Option<Key>);

/// A setup laid out for drawing, before or without a run.
#[derive(Debug, Clone)]
pub struct Ready {
    /// What it was laid out from ([`camcraft_session::runs::stage::ready`]),
    /// which of its models had loaded, each as it was loaded, and for a
    /// setup that starts from another, what the run of that one it stands on
    /// was read from (decision 0108); none for a layout or a model laid out
    /// to be shown alone ([`Ready::alone`]).
    pub(super) laid_from: Option<LaidFrom>,
    /// The part and stock in the setup's frame, or why not. Shared with the
    /// worker that casts its shadow ([`Document::shadows_wanted`]).
    ///
    /// [`Document::shadows_wanted`]: super::Document::shadows_wanted
    pub prepared: Result<Arc<Prepared>, String>,
    /// Whether it is laid out as the job has it: not where its work zero was
    /// picked on something no longer there, and is drawn from the model's
    /// own zero instead. Only then may a run take it.
    pub(super) exact: bool,
    /// Whether it is laid out from a model or a part drawn moved while it
    /// is placed again ([`super::stand_in`]): drawn, and nothing worked out
    /// from it, neither a run nor its part's shadow.
    pub(super) stood_in: bool,
    /// Whether it could not be laid out because blocks of two of its places
    /// overlap, seen from above: said under its places, where they are
    /// moved apart.
    pub overlap: bool,
    /// Whether it could not be laid out because it has no model to cut: a
    /// new job's setup, or one whose layout holds none. The view then says
    /// nothing, not that something is to be put right.
    pub no_model: bool,
    /// Why the part's shadow could not be cast, once the worker has tried.
    pub(super) shadow_failed: Option<String>,
    /// What its part's shadow is cast from, to keep it by and find it again.
    pub(super) shadow_key: ShadowKey,
    /// Stock edges, the grain on its underside where it says which way it runs,
    /// the fixtures' clearances, and the work-zero axes.
    pub outline: Vec<Outline>,
    /// Which way the grain drawn runs in the setup's level: what the stock
    /// is made of moves nothing laid out, so only the outline is drawn again
    /// where it changes.
    pub(super) grain: Option<glam::DVec2>,
    /// Tells this outline's uploads from any other: a new one where only the
    /// grain changed.
    pub outline_key: u64,
    /// Tells this made-ready setup's uploads from any other.
    pub key: u64,
    /// What its zero is, said under the pointer, where a quiet cross marks
    /// it: a layout's or a model's shown alone. A setup's work zero has its
    /// coloured axes and says nothing.
    pub zero_said: Option<&'static str>,
}

impl Ready {
    /// The part's silhouette, its shadow from above: `Ok(None)` while it is
    /// being cast, off the window's thread, since a large part takes a while.
    /// Never casts it here.
    pub fn silhouette(&self) -> Result<Option<&Region>, String> {
        let prepared = self.prepared.as_ref().map_err(Clone::clone)?;
        match (prepared.cast_shadow(), &self.shadow_failed) {
            (Some(shadow), _) => Ok(Some(shadow.area())),
            (None, Some(why)) => Err(format!("the part's silhouette: {why}")),
            (None, None) => Ok(None),
        }
    }
}

/// How a setup is being looked at: its own camera, playhead and choices, kept
/// while another is shown.
#[derive(Debug, Clone)]
pub struct SetupView {
    /// The camera, once it has been shown.
    pub camera: Option<Camera>,
    /// Frames the camera once, on the first setup made ready that has a part.
    pub framing: u64,
    /// Where the program stands: what the timeline, the keys and playback move.
    pub at: Playhead,
    /// The time in the program, in seconds, the playhead stood at before an
    /// edit cut its run back short of it: where it stands again once a new
    /// run reaches it. Let go once it is reached, or the playhead is moved.
    pub resume: Option<f64>,
    /// Playing, and how.
    pub transport: Transport,
    /// The cutter at the playhead.
    pub show_cutter: bool,
    /// What each look shows of the part and the toolpaths.
    pub looks: Looks,
    /// What to draw, but for which operations ([`SetupView::ops_shown`]).
    pub view: View,
    /// The operations whose toolpaths are not drawn, by name: each stays
    /// hidden wherever in the order it is moved to.
    pub hidden: BTreeSet<String>,
    /// The operations the analysis reads.
    pub picked: crate::analyze::Picked,
    /// The machine whose run is shown, where the setup is written for more
    /// than one and one was chosen ([`super::Document::shown_machine`]): a
    /// choice of its own, which selecting a machine does not change.
    pub run_on: Option<String>,
    /// The bounds of what was shown when it was last left for something
    /// else: shown again with other bounds, it is fitted again, keeping the
    /// angle it is seen from.
    pub left_bounds: Option<camcraft_geom::mesh::Aabb>,
}

/// The ways a setup is looked at, each showing its own things.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// As designed: the part, Simulate off.
    Part,
    /// Simulated: the material cut as far as the playhead.
    Playback,
}

/// Whether a look shows the part and the toolpaths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    pub part: bool,
    pub toolpaths: bool,
}

/// What each look shows. As designed, the part and its toolpaths;
/// simulated, the material alone until more is asked for, the material being
/// what it is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Looks {
    part: Shown,
    playback: Shown,
}

impl Default for Looks {
    fn default() -> Self {
        Self {
            part: Shown {
                part: true,
                toolpaths: true,
            },
            playback: Shown {
                part: false,
                toolpaths: false,
            },
        }
    }
}

impl Looks {
    /// What `look` shows.
    pub fn of(&self, look: Look) -> Shown {
        match look {
            Look::Part => self.part,
            Look::Playback => self.playback,
        }
    }

    /// What `look` shows, to change.
    pub fn of_mut(&mut self, look: Look) -> &mut Shown {
        match look {
            Look::Part => &mut self.part,
            Look::Playback => &mut self.playback,
        }
    }
}

/// Playback: whether it plays, which way, how fast, and where it stops by itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transport {
    /// Playing.
    pub playing: bool,
    /// Playing backwards.
    pub reverse: bool,
    /// Machining seconds per second.
    pub speed: f64,
    /// Pause on reaching a failed check or a steep descent.
    pub stop_at_problems: bool,
    /// Pause at the end of each operation.
    pub stop_at_op_end: bool,
    /// How the material is coloured.
    pub color: ColorMode,
}

impl Default for Transport {
    fn default() -> Self {
        Self {
            playing: false,
            reverse: false,
            speed: 10.0,
            stop_at_problems: true,
            stop_at_op_end: false,
            color: ColorMode::Material,
        }
    }
}

impl Default for SetupView {
    fn default() -> Self {
        Self {
            camera: None,
            framing: next_key(),
            at: Playhead::default(),
            resume: None,
            transport: Transport::default(),
            show_cutter: true,
            looks: Looks::default(),
            view: View {
                stock: true,
                ..View::default()
            },
            hidden: BTreeSet::new(),
            picked: crate::analyze::Picked::default(),
            run_on: None,
            left_bounds: None,
        }
    }
}

impl SetupView {
    /// The operations of `scene` drawn, a bit each in its order
    /// ([`View::ops`]).
    pub fn ops_shown(&self, scene: &Scene) -> u128 {
        let hidden = scene.ops.iter().enumerate();
        hidden
            .filter(|(_, op)| self.hidden.contains(&op.name))
            .fold(u128::MAX, |shown, (i, _)| shown & !op_bit(i))
    }
}

/// Operation `i`'s bit of [`View::ops`]: none past its last.
pub fn op_bit(i: usize) -> u128 {
    let i = u32::try_from(i).unwrap_or(u32::MAX);
    1u128.checked_shl(i).unwrap_or(0)
}

/// A setup's run in flight.
#[derive(Debug)]
pub struct Running {
    /// Which run it is, to tell its word from a run's since superseded.
    pub seq: u64,
    /// The job as it was sent.
    pub job: Job,
    /// Which setup of `job` it is, by its place there.
    pub index: usize,
    /// The keys of what it was sent from, to tell what has changed since.
    pub keys: Arc<SetupKeys>,
    /// To stop it, and to see how far each operation has got.
    pub control: Control,
    /// When it was sent.
    pub began: Instant,
    /// What it has started on of its own, not an operation's: laying out,
    /// verifying or checking; and since when.
    pub stage: (Stage, Instant),
    /// Each operation's work, by its place, once started, and since when.
    pub ops: Vec<Option<(OpWork, Instant)>>,
    /// Each operation it keeps from before, by its place.
    pub kept: Vec<bool>,
    /// How many operations it has made so far, from the first cut.
    pub made: usize,
    /// The order it cuts its operations in, each by its place as listed,
    /// where it groups them by tool and that moves any
    /// ([`camcraft_engine::run::SetupResult::order`]): empty, as listed.
    pub order: Vec<usize>,
    /// Each operation's passes shown while being worked out
    /// ([`camcraft_toolpath::control::Watch::show`]), as lines to draw, by its
    /// place; and how many passes of each have been taken.
    pub(super) shown: Vec<(Vec<Outline>, usize)>,
    /// Those of the operations not yet made, together, as drawn.
    pub preview: Highlight,
    /// Tells this preview's upload from any other.
    pub preview_key: u64,
    /// When the preview was last made again.
    pub(super) previewed: Instant,
}

impl Running {
    /// Whether operation `op`, by its place as listed, is made already:
    /// those cut first are.
    pub fn made_already(&self, op: usize) -> bool {
        self.order.iter().position(|&i| i == op).unwrap_or(op) < self.made
    }

    /// The operation it is making, by its place as listed: the first cut of
    /// those not made. Past the last, it has made them all.
    pub(super) fn making(&self) -> usize {
        self.order.get(self.made).copied().unwrap_or(self.made)
    }

    /// Draw again what the operations not yet made have shown.
    pub(super) fn preview_again(&mut self) {
        self.preview.lines = self
            .shown
            .iter()
            .enumerate()
            .filter(|(op, _)| !self.made_already(*op))
            .flat_map(|(_, (lines, _))| lines.iter().copied())
            .collect();
        self.preview_key = next_key();
    }
}

/// What an operation's work is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpWork {
    /// Working out its passes: at once with the others where it can be.
    Planning,
    /// Linking them over the material, and cutting them into it, in turn.
    Cutting,
}

/// Why a setup is left as it is, not generated by itself, until something it
/// is made from changes.
#[derive(Debug, Clone, PartialEq)]
pub enum Halt {
    /// It was stopped.
    Stopped,
    /// Its run failed, at operation `at`, for `why`.
    Failed {
        /// The operation it failed at, by its place as listed: the first
        /// cut of those it had not made. Past the last, it failed after them
        /// all.
        at: usize,
        /// Why, to read.
        why: String,
    },
}

/// What a setup keeps of its runs for one machine: its last run, the one in
/// flight, why it is left as it is, and its material. A setup is
/// generated for each machine that cuts it
/// ([`camcraft_job::Job::machines_of`]); [`SetupState`] keeps the
/// machine shown's in its own fields and the others' here.
#[derive(Debug, Default)]
pub struct MachineRun {
    ran: Option<RanSetup>,
    running: Option<Running>,
    halted: Option<(Arc<SetupKeys>, Halt)>,
    live: Option<LiveStock>,
    outgoing: Option<LiveStock>,
    analysis: Option<crate::analyze::Analysis>,
}

impl SetupState {
    /// Its last run for each machine, to change.
    pub(super) fn runs_mut(&mut self) -> impl Iterator<Item = &mut RanSetup> {
        self.others
            .iter_mut()
            .filter_map(|(_, m)| m.ran.as_mut())
            .chain(self.ran.as_mut())
    }
}

/// A setup's runs for one machine, to read: those [`SetupState`] keeps in its
/// own fields, or one of the others'.
#[derive(Debug, Clone, Copy)]
pub struct RunOf<'a> {
    /// Its last run.
    pub ran: Option<&'a RanSetup>,
    /// Its run in flight.
    pub running: Option<&'a Running>,
    /// Why it is left as it is.
    pub halted: Option<&'a (Arc<SetupKeys>, Halt)>,
}

/// Everything about one setup that is not in the job.
///
/// Made with the keep its runs are kept in ([`SetupState::new`]), the
/// document's: there is no state of a setup without it.
#[derive(Debug)]
pub struct SetupState {
    /// The machine whose runs the fields below keep, by name: the one shown
    /// ([`super::Document::shown_machine`]).
    pub machine: Option<String>,
    /// Its runs for every other machine it has been generated for, by name.
    pub(super) others: Vec<(Option<String>, MachineRun)>,
    /// Its last run: as far as it has got, while one is in flight.
    pub ran: Option<RanSetup>,
    /// The run in flight, if any.
    pub running: Option<Running>,
    /// Why it is left as it is, and what it was made from then: while it is
    /// still made from that, it is not generated by itself.
    pub halted: Option<(Arc<SetupKeys>, Halt)>,
    /// How it is laid out now.
    pub ready: Option<Ready>,
    /// The setup made ready, by its key, whose part's shadow a worker is casting: one at
    /// a time, so a setup made ready again and again while one is cast (a stock's
    /// size typed in) waits for it rather than starting more.
    pub(super) casting: Option<(u64, ShadowKey)>,
    /// How it is being looked at.
    pub view: SetupView,
    /// Its material, played back or shown while setting up, once it has been
    /// followed: perhaps of a run since replaced, until the new one's is.
    pub live: Option<LiveStock>,
    /// The material of the run before, drawn until `live` has its own, so the
    /// view does not go blank between runs ([`SetupState::drawn_stock`]).
    pub outgoing: Option<LiveStock>,
    /// What a later run of it can keep and link again of its runs, for every
    /// machine: each one's last run as far as it stands, and its operations'
    /// passes ([`SetupStore`]). Its runs are kept and cut back there as they
    /// are here, so the two say the same.
    pub(super) store: SetupStore,
    /// What the Analyze tab shows of its last run, once it has been shown.
    pub analysis: Option<crate::analyze::Analysis>,
    /// Its program as posted for the machine shown, and how the dock's
    /// G-code tab looks at it, once the tab has been shown.
    pub program: crate::playback::program::Program,
}

impl SetupState {
    /// A setup's state with nothing in it yet, the stages of its operations'
    /// work kept in `keep`, the document's, with every other setup's.
    pub fn new(keep: &Arc<Keep>) -> Self {
        Self {
            machine: None,
            others: Vec::new(),
            ran: None,
            running: None,
            halted: None,
            ready: None,
            casting: None,
            view: SetupView::default(),
            live: None,
            outgoing: None,
            store: SetupStore::new(Arc::clone(keep)),
            analysis: None,
            program: crate::playback::program::Program::default(),
        }
    }

    /// The place among its shown run's operations, and its scene's, of
    /// its operation `index`, by its place as listed: where the run cut
    /// them tool by tool, the place it was cut at (decision 0122).
    pub fn place_of(&self, index: usize) -> usize {
        self.ran
            .as_ref()
            .map_or(index, |r| r.ran.result.place_of(index))
    }

    /// Its operation, by its place as listed, that its shown run's, and its
    /// scene's, operation at `place` is of ([`SetupState::place_of`]).
    pub fn listed_at(&self, place: usize) -> usize {
        self.ran
            .as_ref()
            .map_or(place, |r| r.ran.result.listed_at(place))
    }

    /// Its runs for the machine its fields keep, taken out of them.
    fn take_run(&mut self) -> MachineRun {
        MachineRun {
            ran: self.ran.take(),
            running: self.running.take(),
            halted: self.halted.take(),
            live: self.live.take(),
            outgoing: self.outgoing.take(),
            analysis: self.analysis.take(),
        }
    }

    /// `run` put into its fields.
    fn put_run(&mut self, run: MachineRun) {
        self.ran = run.ran;
        self.running = run.running;
        self.halted = run.halted;
        self.live = run.live;
        self.outgoing = run.outgoing;
        self.analysis = run.analysis;
    }

    /// Its fields made to keep machine `machine`'s runs, the ones they kept
    /// put by: nothing drawn or played moves.
    fn swap_to(&mut self, machine: Option<&str>) {
        if self.machine.as_deref() == machine {
            return;
        }
        let was = self.take_run();
        let next = match self
            .others
            .iter()
            .position(|(m, _)| m.as_deref() == machine)
        {
            Some(i) => self.others.swap_remove(i).1,
            None => MachineRun::default(),
        };
        let from = std::mem::replace(&mut self.machine, machine.map(str::to_string));
        self.others.push((from, was));
        self.put_run(next);
    }

    /// Show its runs for machine `machine`: its fields keep them, and the
    /// playhead stays where it was as far as the run shown goes.
    pub fn show_machine(&mut self, machine: Option<&str>) {
        if self.machine.as_deref() == machine {
            return;
        }
        self.swap_to(machine);
        let end = self.ran.as_ref().map_or(0, |r| r.scene.segments.len());
        let view = &mut self.view;
        if view.at.shown > end {
            view.at = Playhead::at(end);
        }
        view.transport.playing = false;
    }

    /// Do `f` with its fields keeping machine `machine`'s runs, and put them
    /// back as they were: what is shown does not change.
    pub(super) fn with_machine<R>(
        &mut self,
        machine: Option<&str>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let shown = self.machine.clone();
        self.swap_to(machine);
        let r = f(self);
        self.swap_to(shown.as_deref());
        r
    }

    /// Its runs for machine `from` kept as machine `to`'s: it was renamed. The
    /// job each was made from calls it that too, and one in flight ends as
    /// `to`'s.
    pub(super) fn rename_machine(&mut self, from: &str, to: &str) {
        let renamed = |name: &mut Option<String>| {
            if name.as_deref() == Some(from) {
                *name = Some(to.to_string());
            }
        };
        let in_job = |job: &mut Job| {
            if let Some(m) = job.machine_mut(from) {
                m.name = to.to_string();
            }
        };
        renamed(&mut self.machine);
        renamed(&mut self.view.run_on);
        for (name, _) in &mut self.others {
            renamed(name);
        }
        self.store.rename_machine(from, to);
        for run in self.runs_mut() {
            renamed(&mut run.ran.machine);
            renamed(&mut run.scene.machine);
            in_job(&mut run.job);
            run.keys = renamed_keys(&run.keys, from, to);
        }
        let others = self
            .others
            .iter_mut()
            .map(|(_, r)| (&mut r.running, &mut r.halted));
        let own = std::iter::once((&mut self.running, &mut self.halted));
        for (running, halted) in own.chain(others) {
            if let Some(running) = running {
                in_job(&mut running.job);
                running.keys = renamed_keys(&running.keys, from, to);
            }
            if let Some((keys, _)) = halted {
                *keys = renamed_keys(keys, from, to);
            }
        }
    }

    /// Its runs for machine `machine`, to read.
    pub fn run_for(&self, machine: Option<&str>) -> RunOf<'_> {
        if self.machine.as_deref() == machine {
            return RunOf {
                ran: self.ran.as_ref(),
                running: self.running.as_ref(),
                halted: self.halted.as_ref(),
            };
        }
        match self.others.iter().find(|(m, _)| m.as_deref() == machine) {
            Some((_, r)) => RunOf {
                ran: r.ran.as_ref(),
                running: r.running.as_ref(),
                halted: r.halted.as_ref(),
            },
            None => RunOf {
                ran: None,
                running: None,
                halted: None,
            },
        }
    }

    /// Every machine it keeps runs for, by name: the one shown first.
    pub fn machines(&self) -> Vec<Option<String>> {
        std::iter::once(self.machine.clone())
            .chain(self.others.iter().map(|(m, _)| m.clone()))
            .collect()
    }

    /// Show `ran` as its run: what a run has made so far, or all of it. A
    /// setup shown for the first time plays back from its first move, every
    /// operation visible; one shown again, as each change is generated, has
    /// its playhead at the same time in the program as before the change
    /// ([`SetupView::resume`]), as far as the new run goes, paused.
    pub fn show_run(&mut self, ran: RanSetup) {
        self.store.keep(&ran.keys, &ran.ran.result);
        let now = self.ran.as_ref().map(|r| r.scene.time_of(self.view.at));
        let want = self.view.resume.or(now);
        let scene = &ran.scene;
        let total = scene.total_time();
        let end = scene.segments.len();
        let at = want.map(|t| scene.locate(t.min(total)));
        // Short of it, the time asked for is kept for the run to come.
        self.view.resume = self.view.resume.filter(|t| *t > total);
        // The material stays, drawn until the new run's takes its place.
        self.ran = Some(ran);
        self.fit_view(at, end);
    }

    /// Keep `ran` as its run for its fields' machine, not shown: the view
    /// stays as it is.
    pub(super) fn keep_run(&mut self, ran: RanSetup) {
        self.store.keep(&ran.keys, &ran.ran.result);
        self.ran = Some(ran);
    }

    /// The view made to fit a run `end` segments long: the playhead `at`
    /// the time it stood at, paused; or, the first shown, at its start with
    /// every operation visible.
    fn fit_view(&mut self, at: Option<Playhead>, end: usize) {
        let view = &mut self.view;
        view.transport.playing = false;
        match at {
            Some(at) if at.shown <= end => view.at = at,
            Some(_) => view.at = Playhead::at(end),
            None => {
                view.at = Playhead::default();
                view.hidden.clear();
            }
        }
    }

    /// Forget its last run and everything drawn from it, the playhead and the
    /// material among them, as before it ever ran. The camera and what is ticked
    /// under Show are kept. Its passes stay kept, to link again.
    pub fn forget_run(&mut self) {
        self.store.cut_back(self.machine.as_deref(), 0);
        // Where it stood, for the new run to come back to.
        if let Some(t) = self.ran.as_ref().map(|r| r.scene.time_of(self.view.at)) {
            self.view.resume.get_or_insert(t);
        }
        self.ran = None;
        self.live = None;
        self.outgoing = None;
        let view = &mut self.view;
        view.at = Playhead::default();
        view.transport.playing = false;
    }

    /// The material to draw: its run's, once its thread has filled it, and
    /// until then the run's before.
    pub fn drawn_stock(&self) -> Option<&LiveStock> {
        self.live
            .as_ref()
            .filter(|l| l.filled())
            .or(self.outgoing.as_ref())
    }

    /// As [`SetupState::drawn_stock`], to note what of it was uploaded.
    pub fn drawn_stock_mut(&mut self) -> Option<&mut LiveStock> {
        match &mut self.live {
            Some(l) if l.filled() => Some(l),
            _ => self.outgoing.as_mut(),
        }
    }

    /// Keep only the first `kept` operations of its last run: their toolpaths
    /// and material. The playhead stops and comes back to their end if
    /// it was past it. None kept is the run forgotten.
    pub fn cut_run_back(&mut self, kept: usize) {
        if self.ran.is_none() {
            return;
        }
        if kept == 0 {
            self.forget_run();
            return;
        }
        let was = self.ran.as_ref().map(|r| r.scene.time_of(self.view.at));
        self.trim_run(kept);
        let end = self.ran.as_ref().map_or(0, |r| r.scene.segments.len());
        let view = &mut self.view;
        if view.at.shown >= end {
            view.at = Playhead::at(end);
            // Where it stood, for the new run to come back to.
            if let Some(t) = was {
                view.resume.get_or_insert(t);
            }
        }
        view.transport.playing = false;
    }

    /// Keep only the first `kept` operations of its last run, as
    /// [`SetupState::cut_run_back`] does, leaving the view as it is: for a
    /// run of a machine not shown.
    ///
    /// A run cut back did not get to the end any more, and says so
    /// ([`camcraft_session::Ran::finished`]). It still holds the keys of the
    /// job it was made from, so with the job put back to that, an edit
    /// undone before the setup was generated again or after generating it
    /// failed, it would otherwise read as whole and up to date, and be
    /// posted without the operations cut from it.
    pub(super) fn trim_run(&mut self, kept: usize) {
        let Some(ran) = self.ran.as_mut() else {
            return;
        };
        self.store.cut_back(self.machine.as_deref(), kept);
        if kept == 0 {
            self.ran = None;
            self.live = None;
            self.outgoing = None;
            return;
        }
        if kept < ran.ran.result.operations.len() {
            // What was checked was the whole of it.
            ran.ran.finished = false;
            ran.ran.checks = Default::default();
        }
        let result = &mut ran.ran.result;
        result.operations.truncate(kept);
        result.keyframes.truncate(kept + 1);
        result.named.truncate(kept + 1);
        keep_first(&mut ran.scene, kept);
        ran.marks = marks(&ran.ran, &ran.scene);
        ran.scene_key = next_key();
    }
}

/// Whether the last run was laid out as the setup is now, so its paths belong on
/// the part as drawn.
pub fn paths_fit(state: &SetupState) -> bool {
    run_fits(state, state.ran.as_ref())
}

/// Whether `ran`, a run of the setup for any of its machines, was laid out as
/// the setup is now ([`paths_fit`]).
pub(super) fn run_fits(state: &SetupState, ran: Option<&RanSetup>) -> bool {
    match (ran, &state.ready) {
        (Some(ran), Some(ready)) => ready.prepared.as_ref().is_ok_and(|p| {
            let r = &ran.ran.result;
            p.places == r.places && p.stocks == r.stocks && p.standing == r.standing
        }),
        (Some(_), None) => true,
        _ => false,
    }
}

/// Whether the setup is simulated: Simulate `on`, and its last run laid out
/// as the setup is now. Otherwise it is shown as designed, until a run that
/// fits comes, with Simulate still on.
pub fn playing_back(state: &SetupState, on: bool) -> bool {
    on && paths_fit(state)
}

/// Whether its run is out of date: it has one, laid out as the setup no longer
/// is, so it plays back only once it is generated again.
pub fn out_of_date(state: &SetupState) -> bool {
    state.ran.is_some() && !paths_fit(state)
}

/// Cut `scene` back to its first `kept` operations: what
/// [`crate::from_run::scene_of`] makes
/// of them alone. Each operation's segments, their times and its steep descents
/// come from it and the ones before, so they stand as they are; only the counts
/// of what is left are made again.
pub(super) fn keep_first(scene: &mut Scene, kept: usize) {
    let Some(end) = scene.ops.get(kept).map(|o| o.first) else {
        return;
    };
    scene.segments.truncate(end);
    scene.ops.truncate(kept);
    // Deepest first, in machine order among equals, as they were.
    scene.steep.retain(|s| s.op < kept);
    scene.role_counts.fill(0);
    for s in &scene.segments {
        if let Some(c) = scene
            .role_counts
            .get_mut(camcraft_view::roles::role_index(s.role) as usize)
        {
            *c += 1;
        }
    }
    scene.shade_counts = camcraft_view::shading::counts(scene);
}
