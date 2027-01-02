//! Running a job's setups, and what came of it: what a run needs and what it does
//! with each operation, where each setup and operation stands, and each setup laid
//! out for drawing.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use camcraft_engine::arrange::Arrangement;
use camcraft_engine::run::{Made, Plan, SetupTabs, Stage, reaches_passes, standing_of};
use camcraft_engine::setup::frame::Frame;
use camcraft_engine::setup::{Bodies, PrepareError, Prepared, prepare, prepare_standing};
use camcraft_geom::mesh::Aabb;
use camcraft_geom::shadow::Shadow;
use camcraft_job::orientation::Orientation;
use camcraft_job::stand::Stand;
use camcraft_job::{Job, JobError, Operation, Origin, machine_shapes};
use camcraft_session::runs::stage::{self, SetupKeys};
use camcraft_session::{
    LaidOut, Model, Models, Ran, SessionError, SetupStore, check_runnable, reads_alone,
    start_machine,
};
use camcraft_toolpath::control::Control;
use camcraft_toolpath::keep::Key;
use camcraft_toolpath::path::tabs::TabBar;
use glam::{DVec2, DVec3};

use super::{
    Document, Given, Halt, Level, ModelKey, ModelSlot, OpWork, RanSetup, Ready, Running,
    SetupState, SlotOf, next_key,
};
use crate::playback::transport::marks;
use crate::worker::Request;
use camcraft_view::scene::{Scene, box_edges};
use camcraft_view::viewport::{Highlight, Outline, OutlineKind};

/// The keys of what each setup is made from now ([`camcraft_session::runs::stage`]),
/// for each machine asked for, and of what each is laid out from: made once
/// for each state of the job, its folder, its models as loaded and its
/// sheets' arrangements, as each is first asked for, and kept until one of
/// those changes. The tree asks for them every frame; a frame in which
/// nothing changed makes none.
#[derive(Debug, Default)]
pub struct StageMemo {
    /// What they were made from: none before any was.
    made_from: Option<MadeFrom>,
    keys: HashMap<(usize, Option<String>), Option<Arc<SetupKeys>>>,
    readies: HashMap<usize, Option<Key>>,
    /// How many keys have been made: for a test to tell that none was.
    made: usize,
}

/// What the keys [`StageMemo`] keeps were made from: the job, where it is
/// saved, each model's slot (each loaded one kept, so another can never be
/// taken for it by where it was), and each arrangement kept. The parts
/// placed are not: no key is made from where a body was placed, which the
/// job says.
#[derive(Debug)]
struct MadeFrom {
    job: Job,
    path: Option<std::path::PathBuf>,
    models: Vec<(String, ModelKey, Option<Arc<Model>>)>,
    arrangements: Vec<Option<Arc<Arrangement>>>,
}

impl MadeFrom {
    fn of(doc: &Document) -> Self {
        Self {
            job: doc.job.clone(),
            path: doc.path.clone(),
            models: doc
                .models
                .iter()
                .map(|(n, s)| (n.clone(), s.key().clone(), s.model().cloned()))
                .collect(),
            arrangements: doc
                .arrangements
                .iter()
                .map(|(_, r)| r.as_ref().ok().cloned())
                .collect(),
        }
    }

    /// Whether `doc` is as these were taken from it, asked without copying.
    fn is_of(&self, doc: &Document) -> bool {
        self.job == doc.job
            && self.path == doc.path
            && self.models.len() == doc.models.len()
            && self
                .models
                .iter()
                .zip(&doc.models)
                .all(|((n, k, m), (name, slot))| {
                    n == name && k == slot.key() && same_shared(m.as_ref(), slot.model())
                })
            && self.arrangements.len() == doc.arrangements.len()
            && self
                .arrangements
                .iter()
                .zip(&doc.arrangements)
                .all(|(a, (_, b))| same_shared(a.as_ref(), b.as_ref().ok()))
    }
}

/// Whether `a` and `b` are the same thing shared, or both nothing.
fn same_shared<T>(a: Option<&Arc<T>>, b: Option<&Arc<T>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (a, b) => a.is_none() && b.is_none(),
    }
}

impl Document {
    /// The memo, made to hold keys of the job as it is now: emptied where
    /// anything they are made from has changed since.
    fn stage_memo(&self) -> std::sync::MutexGuard<'_, StageMemo> {
        let mut memo = self
            .stages
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !memo.made_from.as_ref().is_some_and(|m| m.is_of(self)) {
            memo.made_from = Some(MadeFrom::of(self));
            memo.keys.clear();
            memo.readies.clear();
        }
        memo
    }

    /// The keys of what setup `index` is made from now, generated for
    /// machine `machine`, by name, or for none: `None` for a setup there is
    /// not, or while the arrangement of a sheet it, or a setup it starts
    /// from, uses is being worked out. Made once until something they are
    /// made from changes ([`StageMemo`]).
    pub(super) fn keys_now(&self, index: usize, machine: Option<&str>) -> Option<Arc<SetupKeys>> {
        let wanted = (index, machine.map(str::to_string));
        if let Some(kept) = self.stage_memo().keys.get(&wanted) {
            return kept.clone();
        }
        // Made with the memo let go: the setups it starts from are asked
        // for through it.
        let made = self.keys_made(index, machine).map(Arc::new);
        let mut memo = self.stage_memo();
        memo.made += 1;
        memo.keys.insert(wanted, made.clone());
        made
    }

    /// The keys of what setup `index` is made from now, for the machine it
    /// is shown as generated for ([`Document::shown_machine`]).
    #[cfg(test)]
    pub(super) fn keys_shown(&self, index: usize) -> Option<Arc<SetupKeys>> {
        self.keys_now(index, self.shown_machine(index))
    }

    /// How many keys of what setups are made from have been made so far.
    #[cfg(test)]
    pub(super) fn keys_made_so_far(&self) -> usize {
        self.stage_memo().made
    }

    /// What setup `index` is laid out from now ([`stage::ready`]), as
    /// [`Document::keys_now`] keeps its keys.
    fn ready_key(&self, index: usize) -> Option<Key> {
        if let Some(kept) = self.stage_memo().readies.get(&index) {
            return *kept;
        }
        let made = self.arrangement_for(index).and_then(|arrangement| {
            let models = self.models_given(index);
            stage::ready(
                &self.job,
                index,
                &Models::arranged(models.iter().map(|(n, m)| (*n, &***m)), &arrangement),
            )
        });
        let mut memo = self.stage_memo();
        memo.made += 1;
        memo.readies.insert(index, made);
        made
    }

    /// The keys of what setup `index` is made from now, for machine
    /// `machine`, made afresh: of its models as a run of it is given them,
    /// those loaded from the files the job names, standing where the
    /// arrangement a run of it takes stands them; and of each setup it starts
    /// from, for the machine its run is taken for.
    fn keys_made(&self, index: usize, machine: Option<&str>) -> Option<SetupKeys> {
        let job = &self.job;
        let starts = job
            .starts(index)
            .unwrap_or_default()
            .into_iter()
            .map(|earlier| self.keys_now(earlier, start_machine(job, earlier, machine)))
            .collect::<Option<Vec<_>>>()?;
        let starts: Vec<&SetupKeys> = starts.iter().map(|k| &**k).collect();
        let arrangement = self.arrangement_for(index)?;
        let models = self.models_given(index);
        stage::keys(
            job,
            index,
            machine,
            &Models::arranged(models.iter().map(|(n, m)| (*n, &***m)), &arrangement),
            &starts,
        )
    }

    /// The models of setup `index` a run of it is given, by name: each
    /// loaded from the file the job names now.
    fn models_given(&self, index: usize) -> Vec<(&str, &Arc<Model>)> {
        let dir = self.dir();
        self.job
            .models_for(index)
            .into_iter()
            .filter_map(|def| match self.models.get(&def.name) {
                Some(ModelSlot::Ready(key, model, _))
                    if key.path == ModelKey::of(&dir, def, self.job.tolerance).path =>
                {
                    Some((def.name.as_str(), model))
                }
                _ => None,
            })
            .collect()
    }
}

/// What a setup's part's shadow on the bed is cast from: at each of its
/// places, how its layout sits there and where (the position's bits), and
/// each part it machines in its order, as loaded and placed (its file,
/// units, tolerance and placement, [`ModelKey`]), or `None` for one not
/// loaded, and where its copies stand. Two setups made ready with the same
/// cast the same shadow there, whatever their stock or work zero, which only
/// moves it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShadowKey {
    places: Vec<PlaceShadow>,
}

/// Whether a setup could not be laid out for `why` because it has no model to
/// cut: its layout holds none, or it machines none of them.
fn no_model(why: Option<&PrepareError>) -> bool {
    matches!(why, Some(PrepareError::Job(JobError::NoModels(_))))
}

impl Ready {
    /// The one setup of `job`, made to show a layout or a model alone
    /// ([`super::alone`]), laid out from `bodies` as a setup made ready is,
    /// from the model's own zero, and never run: its blocks drawn where
    /// `blocks`, else only its parts. Its zero is marked by a quiet cross,
    /// not a work zero's axes, a layout having no machine zero: a layout's
    /// (`blocks`) only where it places a model by position, measured from
    /// there, not one a sheet arranges; a model's always, its own zero, which
    /// its turn and scale go about. Its shadow is never cast, as nothing is
    /// picked on it that needs one.
    pub(super) fn alone(job: &Job, bodies: &Bodies<'_>, blocks: bool) -> Self {
        let laid = prepare(job, 0, bodies);
        let zero_said = if blocks {
            job.layouts
                .first()
                .is_some_and(|l| l.parts.iter().any(|p| p.sheet.is_none()))
                .then_some(LAYOUT_ZERO)
        } else {
            Some(MODEL_ZERO)
        };
        let zero = if zero_said.is_some() {
            Zero::Quiet
        } else {
            Zero::Unmarked
        };
        // The grain as the layout's stocks lay it, the layout as drawn.
        let grain = job
            .setups
            .first()
            .and_then(|s| job.grain_of(s))
            .and_then(|g| Frame::default().level(g.direction()))
            .filter(|_| blocks);
        let mut lines = laid
            .as_ref()
            .map(|p| outline(p, zero, grain))
            .unwrap_or_default();
        if !blocks {
            lines.retain(|o| !matches!(o.kind, OutlineKind::Stock | OutlineKind::Grain));
        }
        Self {
            laid_from: None,
            exact: true,
            stood_in: false,
            overlap: false,
            no_model: no_model(laid.as_ref().err()),
            prepared: laid.map(Arc::new).map_err(|e| e.to_string()),
            shadow_failed: None,
            shadow_key: ShadowKey { places: Vec::new() },
            outline: lines,
            grain,
            outline_key: next_key(),
            key: next_key(),
            zero_said,
        }
    }
}

/// What a layout's zero is, said under the pointer.
pub const LAYOUT_ZERO: &str = "Layout zero: positions in this layout are measured from here.";

/// What a model's own zero is, said under the pointer.
pub const MODEL_ZERO: &str = "This model's zero, from its file.";

/// How an outline marks the zero it is drawn from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zero {
    /// A setup's work zero: its three coloured axes and the square where they
    /// meet.
    Work,
    /// A layout's or a model's own zero: a small quiet cross.
    Quiet,
    /// Not marked: a work zero not found, or a layout that places nothing by
    /// position.
    Unmarked,
}

impl Zero {
    /// A setup's: its work zero where it was `found`.
    fn work(found: bool) -> Self {
        if found { Self::Work } else { Self::Unmarked }
    }
}

/// What one place of a setup casts its shadow from ([`ShadowKey`]).
#[derive(Debug, Clone, PartialEq, Eq)]
struct PlaceShadow {
    orientation: Orientation,
    position: [u64; 3],
    models: Vec<(Option<ModelKey>, Option<Vec<Stand>>)>,
}

/// How often what operations being worked out have shown is drawn again: a
/// large one shows a million segments, each drawing of which is uploaded
/// whole.
pub const PREVIEW_EVERY: std::time::Duration = std::time::Duration::from_millis(500);

/// How far apart the points of a pass being worked out are drawn, at least:
/// finer than shows at any zoom a part is looked at, and far fewer.
const PREVIEW_POINTS: f64 = 0.25;

/// `pass`, a line of points, as lines to draw in its preview: its points no
/// nearer than [`PREVIEW_POINTS`] to the last drawn, but its last.
fn preview_lines(pass: &[DVec3]) -> Vec<Outline> {
    let mut out = Vec::new();
    let Some((&first, rest)) = pass.split_first() else {
        return out;
    };
    let mut at = first;
    for (i, &p) in rest.iter().enumerate() {
        if p.distance(at) >= PREVIEW_POINTS || i + 1 == rest.len() {
            out.push(Outline {
                a: at,
                b: p,
                kind: OutlineKind::Preview,
            });
            at = p;
        }
    }
    out
}

/// How many parts' shadows a job keeps: enough for its setups and an undo or
/// two, and never without bound.
const KEPT_SHADOWS: usize = 8;

/// Where an operation stands, for the tree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OpStatus {
    /// Its setup has never run, or ran before it was added.
    NotRun,
    /// Its setup is running, and has not started on it yet: it waits for the
    /// operations before it.
    Waiting,
    /// Under way: doing `work` since `since`, `done` of the way through, from
    /// 0 to 1.
    Running {
        /// Since when.
        since: Instant,
        /// What it is doing.
        work: OpWork,
        /// How far it has got.
        done: f64,
    },
    /// Its run failed here.
    Failed,
    /// Made, in this run or the last.
    Done,
    /// Made, with warnings worth reading.
    Warnings,
    /// Made, but it, its tool or its setup as made ready has changed since.
    Stale,
    /// Turned off: left out of every run.
    Disabled,
}

/// Where a setup stands, for the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Never run.
    NotRun,
    /// Running now.
    Running,
    /// Ran and verified.
    Verified,
    /// Ran and verified, with warnings worth reading.
    Warnings,
    /// Ran and did not verify, or a check failed: it would be refused.
    Refused,
    /// Ran, but has changed since, or did not run to the end: generated again
    /// by itself, as soon as editing settles.
    Stale,
    /// Stopped, and not generated again by itself until it changes.
    Stopped,
    /// Its run failed, and it is not generated again by itself until it
    /// changes.
    Failed,
}

impl Status {
    /// How much it asks to be looked at, the most first: of a setup's runs,
    /// the one its dot shows ([`Document::worst`]).
    fn rank(self) -> u8 {
        match self {
            Status::Running => 0,
            Status::Failed => 1,
            Status::Refused => 2,
            Status::Stopped => 3,
            Status::Stale => 4,
            Status::NotRun => 5,
            Status::Warnings => 6,
            Status::Verified => 7,
        }
    }
}

impl Document {
    /// The machine setup `index` is shown as generated for, by name: the one
    /// chosen for it ([`Document::run_on`]), where that machine
    /// still cuts it, else the first that does
    /// ([`Job::first_machine`]). Selecting a machine does not change it.
    pub fn shown_machine(&self, index: usize) -> Option<&str> {
        let setup = self.job.setups.get(index)?;
        let chosen = self
            .setups
            .get(&setup.name)
            .and_then(|s| s.view.run_on.as_deref());
        if let Some(m) = chosen
            && self.job.machines_of(index).contains(&Some(m))
        {
            return Some(m);
        }
        self.job.first_machine(index)
    }

    /// Show setup `name` as run on machine `machine`: a choice kept with how
    /// the setup is looked at.
    pub fn run_on(&mut self, name: &str, machine: &str) {
        self.setup_state_mut(name).view.run_on = Some(machine.to_string());
        self.follow_shown_machines();
    }

    /// The machine setup `name` is shown as generated for, by name.
    pub fn shown_machine_of(&self, name: &str) -> Option<String> {
        self.setup_index(name)
            .and_then(|i| self.shown_machine(i))
            .map(str::to_string)
    }

    /// Every setup's state made to keep the runs of the machine it is shown
    /// for in its fields ([`Document::shown_machine`]), as the view, the
    /// checks, playback and Analyze read them.
    pub fn follow_shown_machines(&mut self) {
        let shown: Vec<(String, Option<String>)> = self
            .job
            .setups
            .iter()
            .enumerate()
            .map(|(i, s)| (s.name.clone(), self.shown_machine(i).map(str::to_string)))
            .collect();
        for (name, machine) in shown {
            if let Some(state) = self.setups.get_mut(&name) {
                state.show_machine(machine.as_deref());
            }
        }
    }

    /// Setup `name`'s state, made where it has none, keeping the runs of the
    /// machine it is shown for in its fields.
    pub(super) fn state_mut(&mut self, name: &str) -> &mut SetupState {
        let machine = self.shown_machine_of(name);
        let state = self.setup_state_mut(name);
        state.show_machine(machine.as_deref());
        state
    }

    /// Setup `name`'s state, made where it has none, its runs kept in the
    /// document's keep with every other setup's.
    pub fn setup_state_mut(&mut self, name: &str) -> &mut SetupState {
        let keep = &self.keep;
        self.setups
            .entry(name.to_string())
            .or_insert_with(|| SetupState::new(keep))
    }

    /// The models setup `index` needs, if every one is loaded, and each part
    /// of its layout, if every one is placed as the layout has it now.
    pub fn models_for_run(&self, index: usize) -> Option<Given> {
        let mut given = Given::default();
        let dir = self.dir();
        for m in self.job.models_for(index) {
            // One still shown as it was while it is read or turned again is
            // not the model the job has now.
            match self.models.get(&m.name)? {
                ModelSlot::Ready(key, model, _) if *key == self.key_in(&dir, m) => {
                    given.files.insert(m.name.clone(), model.clone());
                }
                _ => return None,
            }
        }
        let setup = self.job.setups.get(index)?;
        for layout in setup
            .places
            .iter()
            .filter_map(|p| self.job.layout(&p.layout))
        {
            for (i, part) in layout.parts.iter().enumerate() {
                let key = self.part_key(part)?;
                match self.part_slot(&layout.name, i, part)? {
                    ModelSlot::Ready(k, model, _) if *k == key => {
                        let at = (layout.name.clone(), i);
                        given.parts.insert(at, model.clone());
                    }
                    _ => return None,
                }
            }
        }
        Some(given)
    }

    /// Why setup `name`, or its operation `only` alone, cannot be generated
    /// now, if it cannot; nothing for a setup there is not. Only the operations
    /// the run would work out or keep are checked: the rest are left out, and may
    /// be unfinished.
    pub fn cannot_generate(&self, name: &str, only: Option<usize>) -> Option<String> {
        let machine = self.shown_machine_of(name);
        self.cannot_generate_for(name, machine.as_deref(), only)
    }

    /// As [`Document::cannot_generate`], generated for machine `machine`.
    pub fn cannot_generate_for(
        &self,
        name: &str,
        machine: Option<&str>,
        only: Option<usize>,
    ) -> Option<String> {
        let index = self.setup_index(name)?;
        let setup = self.job.setups.get(index)?;
        if let Some(k) = only
            && setup.operations.get(k).is_some_and(|o| !o.enabled)
        {
            return Some("it is turned off".into());
        }
        // Which operations the run works out or keeps, as `plans` has them, asked
        // of each without copying what would be kept: this is asked every frame.
        let kept = only
            .map(|_| {
                self.store_of(&setup.name).keeps(
                    setup.operations.len(),
                    machine,
                    &|m: Option<&str>| self.keys_now(index, m),
                )
            })
            .unwrap_or_default();
        let runs = |i: usize| match only {
            Some(k) => i == k || kept.get(i) == Some(&true),
            None => true,
        };
        if let Err(e) = check_runnable(&self.job, index, machine, &runs) {
            return Some(e.to_string());
        }
        let dir = self.dir();
        for m in self.job.models_for(index) {
            match self.models.get(&m.name) {
                Some(ModelSlot::Ready(k, ..)) if *k != self.key_in(&dir, m) => {
                    return Some(format!("'{}' is loading", m.name));
                }
                Some(ModelSlot::Ready(..)) => {}
                Some(ModelSlot::Loading(_)) => return Some(format!("'{}' is loading", m.name)),
                Some(ModelSlot::Failed { why, .. }) => return Some(why.clone()),
                None => return Some(format!("'{}' is not loaded", m.name)),
            }
        }
        // Each part of its layout placed where the layout puts it now.
        for layout in setup
            .places
            .iter()
            .filter_map(|p| self.job.layout(&p.layout))
        {
            for (i, part) in layout.parts.iter().enumerate() {
                let want = self.part_key(part);
                match self.part_slot(&layout.name, i, part) {
                    Some(ModelSlot::Ready(k, ..)) if Some(k) == want.as_ref() => {}
                    Some(ModelSlot::Failed { why, .. }) => return Some(why.clone()),
                    _ => return Some(format!("'{}' is being placed", part.model)),
                }
            }
        }
        // Nothing is cut where it may yet stand otherwise.
        self.sheets_hold_back(index)
    }

    /// What a run of setup `index` does with each operation, as what it keeps
    /// of the setup's runs says ([`SetupStore::plans`]): keeps every one made
    /// before and unchanged since, up to the first that is not, with the
    /// material it left; and makes that one and every one after it again,
    /// since each cuts what the ones before it left: linking again the passes
    /// kept for one unchanged itself, and working out the rest. Or, for
    /// operation `only`, makes it alone, keeps the others it can, and leaves
    /// out the rest.
    #[cfg(test)]
    pub fn plans(&self, index: usize, only: Option<usize>) -> Vec<Plan> {
        self.plans_for(index, self.shown_machine(index), only)
    }

    /// As [`Document::plans`], for a run for machine `machine`. A setup
    /// generated for more than one machine keeps, and links again, what its
    /// runs for the others made of the operations that machine cannot change:
    /// each is worked out once for them all, and only what is read of it is
    /// read for each.
    pub fn plans_for(&self, index: usize, machine: Option<&str>, only: Option<usize>) -> Vec<Plan> {
        let Some(setup) = self.job.setups.get(index) else {
            return Vec::new();
        };
        self.store_of(&setup.name)
            .plans(setup.operations.len(), machine, only, &|m: Option<&str>| {
                self.keys_now(index, m)
            })
    }

    /// What setup `name` keeps of its runs for a later run to keep and link
    /// again: nothing, where it has no state.
    pub(super) fn store_of(&self, name: &str) -> Cow<'_, SetupStore> {
        self.setups.get(name).map_or_else(
            || Cow::Owned(SetupStore::new(Arc::clone(&self.keep))),
            |s| Cow::Borrowed(&s.store),
        )
    }

    /// Whether each operation of setup `name` is as it was when the setup last
    /// ran for machine `machine` ([`SetupStore::standing`]): the operation, its
    /// tool, the machine and the grain where they reach it, and where the part
    /// and stock sit and the setups it starts from. Empty when it has not run;
    /// none, while where its parts stand is being worked out.
    fn unchanged(&self, name: &str, machine: Option<&str>) -> Vec<bool> {
        let Some(index) = self.setup_index(name) else {
            return Vec::new();
        };
        let count = self.job.setups.get(index).map_or(0, |s| s.operations.len());
        self.store_of(name)
            .standing(count, machine, &|m: Option<&str>| self.keys_now(index, m))
    }

    /// Whether everything the run whose keys are `kept` was made from is as
    /// setup `index` is now, for the machine it was made for: what is read of
    /// it, its checks among it, stands ([`stage::Against::read_stands`]).
    pub(super) fn read_stands(&self, index: usize, kept: &SetupKeys) -> bool {
        self.keys_now(index, kept.machine())
            .is_some_and(|now| now.against(kept).read_stands())
    }

    /// Take out of each setup's last run what no longer stands: from its first
    /// operation that would cut otherwise now (changed, retooled, turned off,
    /// moved, removed, or with something ahead of it added), to the end. Each
    /// operation cuts the material the ones before it left, so none after a
    /// changed one stands either. Their toolpaths, the cutter and material along
    /// them, and the playhead past them go; the operations before are kept,
    /// drawn and ready to be kept again. With the part, stock or tolerance
    /// changed, nothing stands, and the run is forgotten. A setup it starts
    /// from changed takes nothing out: every path may well stand, and the
    /// run stays drawn, out of date, until it is made again from what that
    /// setup leaves now ([`stage::Against::read_stands`]).
    pub fn invalidate_changed_operations(&mut self) {
        let mut cuts: Vec<(String, Option<String>, usize)> = Vec::new();
        for (index, setup) in self.job.setups.iter().enumerate() {
            let Some(state) = self.setups.get(&setup.name) else {
                continue;
            };
            for machine in state.machines() {
                let Some(ran) = state.run_for(machine.as_deref()).ran else {
                    continue;
                };
                let len = ran.ran.result.operations.len();
                // What shapes every cut, then each operation and its tool
                // ([`stage::Against::first_gone`]); everything, while where its
                // parts stand is being worked out.
                let m = machine.as_deref();
                let first = match self.keys_now(index, m) {
                    Some(now) => now.against(&ran.keys).first_gone(len),
                    None => (len > 0).then_some(0),
                };
                // Cut tool by tool, its operations are not in the order
                // listed, and the order came from all of them: all go
                // (decision 0122).
                let grouped = !ran.ran.result.order.is_empty();
                let first = first.map(|f| if grouped { 0 } else { f });
                if let Some(first) = first {
                    cuts.push((setup.name.clone(), machine, first));
                }
            }
        }
        for (name, machine, first) in cuts {
            if let Some(state) = self.setups.get_mut(&name) {
                if state.machine == machine {
                    state.cut_run_back(first);
                } else {
                    state.with_machine(machine.as_deref(), |s| s.trim_run(first));
                }
            }
        }
    }

    /// Turn operation `index` of `setup` on or off.
    pub fn set_enabled(&mut self, setup: &str, index: usize, on: bool) {
        if let Some(op) = self.operation_mut(setup, index) {
            op.enabled = on;
        }
    }

    /// Note that setup `name` has started running from the job as it is now,
    /// with `control` to stop it and see how far it has got, keeping each
    /// operation `plans` keeps, and say which run it is.
    #[cfg(test)]
    pub fn started(&mut self, name: &str, control: Control, plans: &[Plan]) -> u64 {
        let machine = self.shown_machine_of(name);
        self.started_for(name, machine.as_deref(), control, plans)
    }

    /// As [`Document::started`], for a run for machine `machine`.
    pub fn started_for(
        &mut self,
        name: &str,
        machine: Option<&str>,
        control: Control,
        plans: &[Plan],
    ) -> u64 {
        self.seq += 1;
        let seq = self.seq;
        let job = self.job.clone();
        let Some((index, keys)) = self
            .setup_index(name)
            .and_then(|i| Some((i, self.keys_now(i, machine)?)))
        else {
            return seq;
        };
        let count = keys.operations();
        let kept = (0..count)
            .map(|i| matches!(plans.get(i), Some(Plan::Keep(_))))
            .collect();
        let running = Running {
            seq,
            job,
            index,
            keys,
            control,
            began: Instant::now(),
            stage: (Stage::Preparing, Instant::now()),
            ops: vec![None; count],
            kept,
            made: 0,
            order: Vec::new(),
            shown: vec![(Vec::new(), 0); count],
            preview: Highlight::default(),
            preview_key: next_key(),
            previewed: Instant::now(),
        };
        self.state_mut(name).with_machine(machine, |state| {
            state.running = Some(running);
            // Asked for, so whatever held it back is let go.
            state.halted = None;
        });
        seq
    }

    /// The setup whose run is `seq`, by its name now: renamed since it was
    /// sent, it is found all the same. `None` for a run since superseded, or a
    /// setup since removed.
    /// And the machine it is for.
    fn running_as(&self, seq: u64) -> Option<(String, Option<String>)> {
        self.setups.iter().find_map(|(name, s)| {
            s.machines()
                .into_iter()
                .find(|m| {
                    s.run_for(m.as_deref())
                        .running
                        .is_some_and(|r| r.seq == seq)
                })
                .map(|m| (name.clone(), m))
        })
    }

    /// Do `f` with the state of the setup whose run in flight is `seq`, its
    /// fields keeping that run's machine's runs, and whether that machine is
    /// the one shown: `None` for a run since superseded.
    fn on_run<R>(&mut self, seq: u64, f: impl FnOnce(&mut SetupState, bool) -> R) -> Option<R> {
        let (name, machine) = self.running_as(seq)?;
        let state = self.setups.get_mut(&name)?;
        let shown = state.machine == machine;
        Some(state.with_machine(machine.as_deref(), |s| f(s, shown)))
    }

    /// Run `seq` has started on `stage`. Word from a run since superseded is
    /// dropped.
    pub fn progressed(&mut self, seq: u64, stage: Stage) {
        self.on_run(seq, |state, _| {
            if let Some(running) = state.running.as_mut() {
                progress(running, stage);
            }
        });
    }

    /// Run `seq` has made its first operations, what it has made so far, with
    /// their toolpaths laid out for drawing: shown at once, before the rest are
    /// made. Word from a run since superseded is dropped.
    pub fn so_far(&mut self, seq: u64, ran: Ran, scene: Scene) {
        self.programs_checked = None;
        self.on_run(seq, |state, shown| {
            let Some(running) = state.running.as_mut() else {
                return;
            };
            running.made = ran.result.operations.len();
            running.order.clone_from(&ran.result.order);
            // What is made is drawn as made: its preview goes.
            running.preview_again();
            let (keys, job) = (Arc::clone(&running.keys), running.job.clone());
            let made = RanSetup {
                keys,
                job,
                marks: marks(&ran, &scene),
                ran,
                scene,
                scene_key: next_key(),
            };
            if shown {
                state.show_run(made);
            } else {
                state.keep_run(made);
            }
        });
    }

    /// How far setup `name`'s run in flight, for the machine it is shown
    /// for, has got with its operations together, from 0 to 1
    /// ([`super::progress::Bar::share`]). `None` until it has started on one.
    pub fn generated_share(&self, name: &str) -> Option<f64> {
        let machine = self.shown_machine_of(name);
        self.bar_of(name, machine.as_deref())?.share()
    }

    /// Take into each run in flight the passes its operations' work has shown
    /// since it was last asked, as of `now`, and draw them again: no more
    /// often than [`PREVIEW_EVERY`], since a large operation shows many.
    pub fn take_previews(&mut self, now: Instant) {
        for state in self.setups.values_mut() {
            let Some(running) = state.running.as_mut() else {
                continue;
            };
            if now.saturating_duration_since(running.previewed) < PREVIEW_EVERY {
                continue;
            }
            let mut grew = false;
            for (op, (lines, taken)) in running.shown.iter_mut().enumerate() {
                if op < running.made || running.kept.get(op).copied().unwrap_or(false) {
                    continue;
                }
                let new = running.control.shown_since(op, *taken);
                *taken += new.len();
                grew |= !new.is_empty();
                lines.extend(new.iter().flat_map(|pass| preview_lines(pass)));
            }
            running.previewed = now;
            if grew {
                running.preview_again();
            }
        }
    }

    /// Where operation `index` of setup `name` stands: one of
    /// [`Document::op_statuses`], as the tests ask.
    #[cfg(test)]
    pub fn op_status(&self, name: &str, index: usize) -> OpStatus {
        self.op_statuses(name)
            .get(index)
            .copied()
            .unwrap_or(OpStatus::NotRun)
    }

    /// Setup `name`'s operations, each by its place as listed, in the order
    /// they are cut: tool by tool where it groups them by tool and its last
    /// run for the machine it is shown for found an order for the
    /// operations it has now (decision 0122); otherwise as listed. Turned
    /// off, or with an operation added or taken away since, as listed until
    /// it is generated again.
    pub fn cut_order(&self, name: &str) -> Vec<usize> {
        let Some(setup) = self.setup(name) else {
            return Vec::new();
        };
        let count = setup.operations.len();
        let machine = self.shown_machine_of(name);
        let order = self
            .setups
            .get(name)
            .and_then(|s| s.run_for(machine.as_deref()).ran)
            .map(|r| &r.ran.result.order)
            .filter(|o| setup.group_by_tool && o.len() == count)
            .filter(|o| (0..count).all(|i| o.contains(&i)));
        match order {
            Some(order) => order.clone(),
            None => (0..count).collect(),
        }
    }

    /// Where each operation of setup `name` stands: the tree asks for every
    /// one every frame, so what they share is found once.
    pub fn op_statuses(&self, name: &str) -> Vec<OpStatus> {
        let Some(setup) = self.setup(name) else {
            return Vec::new();
        };
        let machine = self.shown_machine_of(name);
        let machine = machine.as_deref();
        let run = self.setups.get(name).map(|s| s.run_for(machine));
        let running = run.and_then(|r| r.running);
        let ran = run.and_then(|r| r.ran);
        let unchanged = if ran.is_some() {
            self.unchanged(name, machine)
        } else {
            Vec::new()
        };
        let failed_at = run
            .and_then(|r| r.halted)
            .zip(self.setup_index(name))
            .and_then(|((keys, halt), i)| match halt {
                Halt::Failed { at, .. } if self.read_stands(i, keys) => Some(*at),
                _ => None,
            });
        // Where each operation, by its place as listed, was cut, made
        // or being made: cut tool by tool, its place in the order cut.
        let place = |index: usize| ran.map_or(index, |r| r.ran.result.place_of(index));
        let made_place = |index: usize, r: &Running| match r.order.iter().position(|&i| i == index)
        {
            Some(p) => p,
            None => index,
        };
        let status = |(index, op): (usize, &Operation)| {
            if !op.enabled {
                return OpStatus::Disabled;
            }
            // In flight: what it has made is as it stands, below; what it keeps
            // stands as it was; the rest is under way or waiting its turn.
            if let Some(r) = running
                && made_place(index, r) >= r.made
                && !r.kept.get(index).copied().unwrap_or(false)
            {
                return match r.ops.get(index).copied().flatten() {
                    Some((work, since)) => OpStatus::Running {
                        since,
                        work,
                        done: r.control.done(index),
                    },
                    None => OpStatus::Waiting,
                };
            }
            if failed_at == Some(index) {
                return OpStatus::Failed;
            }
            match ran.and_then(|r| r.ran.result.operations.get(place(index))) {
                None => OpStatus::NotRun,
                Some(op) if !op.made.has_paths() => OpStatus::NotRun,
                Some(_) if unchanged.get(index) != Some(&true) => OpStatus::Stale,
                Some(op) if !op.warnings.is_empty() => OpStatus::Warnings,
                Some(_) => OpStatus::Done,
            }
        };
        setup.operations.iter().enumerate().map(status).collect()
    }

    /// Run `seq` has finished: what it made, with its
    /// toolpaths laid out for drawing ([`crate::from_run::scene_of`]) where it ran; or it
    /// was stopped, and what it made so far stands; or it failed, and the
    /// setup is left as it is until it changes. A reply for a run since
    /// superseded, or for a setup since removed, is dropped; one for a setup
    /// renamed since goes to it by its new name.
    pub fn finished(&mut self, seq: u64, result: Result<(Ran, Scene), SessionError>) {
        let Some((setup, machine)) = self.running_as(seq) else {
            return;
        };
        self.programs_checked = None;
        let who = self.who(&setup, machine.as_deref());
        let mut log: Vec<(Level, String)> = Vec::new();
        self.on_run(seq, |state, shown| {
            let Some(running) = state.running.take() else {
                return;
            };
            match result {
                Ok((mut ran, mut scene)) => {
                    // As the job calls its machine now, renamed since or not.
                    ran.machine.clone_from(&machine);
                    scene.machine.clone_from(&machine);
                    log.extend(ran.notes.iter().map(|n| (Level::Info, n.clone())));
                    log.extend(ran.warnings.iter().map(|w| (Level::Warn, w.clone())));
                    log.push(if ran.passed() {
                        (
                            Level::Info,
                            format!("{who} passed its checks: it may be posted"),
                        )
                    } else {
                        (
                            Level::Error,
                            format!("{who} did NOT pass its checks, so it would be refused"),
                        )
                    });
                    let made = RanSetup {
                        keys: running.keys,
                        job: running.job,
                        marks: marks(&ran, &scene),
                        ran,
                        scene,
                        scene_key: next_key(),
                    };
                    if shown {
                        state.show_run(made);
                    } else {
                        state.keep_run(made);
                    }
                }
                // What it made before it was stopped stands, as it was told.
                Err(e) if e.is_stopped() => {}
                Err(e) => {
                    let why = crate::app::explain(&e);
                    state.halted = Some((
                        running.keys,
                        Halt::Failed {
                            at: running.made,
                            why: why.clone(),
                        },
                    ));
                    log.push((Level::Error, format!("{who}: {why}")));
                }
            }
        });
        self.log.extend(log);
    }

    /// Setup `setup` as the log names a run of it for machine `machine`:
    /// `'top'`, or, where it is generated for more than one machine, `'top'
    /// for machine 'router'`.
    fn who(&self, setup: &str, machine: Option<&str>) -> String {
        let several = self
            .setup_index(setup)
            .is_some_and(|i| self.job.machines_of(i).len() > 1);
        match (machine, several) {
            (Some(m), true) => format!("'{setup}' for machine '{m}'"),
            (None, true) => format!("'{setup}' for no machine"),
            _ => format!("'{setup}'"),
        }
    }

    /// Run `seq` ended without a word, for `why`: the setup is left as it is
    /// until it changes, as for a run that failed.
    pub fn lost(&mut self, seq: u64, why: String) {
        self.on_run(seq, |state, _| {
            if let Some(running) = state.running.take() {
                state.halted = Some((
                    running.keys,
                    Halt::Failed {
                        at: running.made,
                        why,
                    },
                ));
            }
        });
    }

    /// Stop generating setup `name`, for every machine it is generated for:
    /// each run in flight, if any, and any run of it by itself until
    /// something it is made from changes. What it has made stands.
    pub fn stop_generating(&mut self, name: &str) {
        self.waiting.retain(|(n, _)| n != name);
        let Some(index) = self.setup_index(name) else {
            return;
        };
        let machines: Vec<Option<String>> = self
            .job
            .machines_of(index)
            .into_iter()
            .map(|m| m.map(str::to_string))
            .collect();
        for machine in machines {
            let Some(keys) = self.keys_now(index, machine.as_deref()) else {
                continue;
            };
            self.state_mut(name)
                .with_machine(machine.as_deref(), |state| {
                    if let Some(running) = &state.running {
                        running.control.stop();
                    }
                    state.halted = Some((keys, Halt::Stopped));
                });
        }
    }

    /// Stop everything the job has under way, as it is closed: every run in
    /// flight, for every machine, and its sheets being arranged. Nobody is
    /// left to take what they make, and each would work on to its end, and
    /// hold the shared threads, for nothing.
    pub fn stop_all_work(&self) {
        for state in self.setups.values() {
            for machine in state.machines() {
                if let Some(running) = state.run_for(machine.as_deref()).running {
                    running.control.stop();
                }
            }
        }
        if let Some((.., control)) = &self.arranging {
            control.stop();
        }
    }

    /// Generate setup `name` by itself again, as it stands, for every machine:
    /// let go of whatever stopped it, or the failure it is left at.
    pub fn resume_generating(&mut self, name: &str) {
        if let Some(state) = self.setups.get_mut(name) {
            for machine in state.machines() {
                state.with_machine(machine.as_deref(), |s| s.halted = None);
            }
        }
    }

    /// Stop each run in flight from the first of its operations that has
    /// changed since it was sent: each one after a changed one cuts what it
    /// leaves, so none of them stands, while the ones before it go on and do.
    /// With what every cut is made from changed, the whole run stops.
    pub fn stop_changed_runs(&self) {
        for (index, setup) in self.job.setups.iter().enumerate() {
            let Some(state) = self.setups.get(&setup.name) else {
                continue;
            };
            for machine in state.machines() {
                let Some(running) = state.run_for(machine.as_deref()).running else {
                    continue;
                };
                // Everything, while where its parts stand is being worked out.
                let first = match self.keys_now(index, running.keys.machine()) {
                    Some(now) => now.against(&running.keys).first_changed(),
                    None => Some(0),
                };
                if let Some(first) = first {
                    running.control.stop_from(first);
                }
            }
        }
    }

    /// The runs that want generating now, by themselves, each a setup and a
    /// machine it is generated for ([`Job::machines_of`]): each that has
    /// something to make and is out of date or has never been generated, that
    /// can be, and is neither running nor left as it is where it stands.
    ///
    /// Where a run of the setup for one machine takes from a run for another
    /// what the machine cannot change ([`Document::shares_runs`]), one is
    /// made at a time, for the machine it is shown for first: the others wait
    /// for it, and take from it. A setup that starts from others waits for
    /// each to be generated as it stands ([`Document::waits_for_start`]).
    pub fn wanting_runs(&self) -> Vec<(String, Option<String>)> {
        let mut out = Vec::new();
        for (index, setup) in self.job.setups.iter().enumerate() {
            let shares = self.shares_runs(index);
            let mut one = false;
            for machine in self.machines_in_turn(index) {
                if self.wants_run(index, machine)
                    && !(shares && one)
                    && !self.waits(&setup.name, machine)
                {
                    out.push((setup.name.clone(), machine.map(str::to_string)));
                    one = true;
                }
            }
        }
        out
    }

    /// Whether the run of setup `index` for machine `machine` wants
    /// generating by itself, whatever it waits for: it has something to
    /// make, is out of date or has never been generated, can be, and is
    /// neither running nor left as it is where it stands
    /// ([`Document::wanting_runs`]).
    pub(super) fn wants_run(&self, index: usize, machine: Option<&str>) -> bool {
        let Some(setup) = self.job.setups.get(index) else {
            return false;
        };
        if !setup.operations.iter().any(|o| o.enabled) {
            return false;
        }
        let run = self.setups.get(&setup.name).map(|s| s.run_for(machine));
        let busy = run.is_some_and(|r| r.running.is_some());
        let held = run
            .and_then(|r| r.halted)
            .is_some_and(|(keys, _)| self.read_stands(index, keys));
        !busy
            && !held
            && matches!(
                self.status_for(&setup.name, machine),
                Status::NotRun | Status::Stale
            )
            && self
                .cannot_generate_for(&setup.name, machine, None)
                .is_none()
    }

    /// The machines setup `index` is generated for, the one it is shown for
    /// first: the order its runs are made in where each takes from the ones
    /// before ([`Document::shares_runs`]).
    pub fn machines_in_turn(&self, index: usize) -> Vec<Option<&str>> {
        let shown = self.shown_machine(index);
        let mut machines = self.job.machines_of(index);
        machines.sort_by_key(|m| *m != shown);
        machines
    }

    /// Whether a run of setup `index` for one of its machines takes anything
    /// from a run for another: it is generated for more than one, and some
    /// operation it makes has passes no machine changes ([`reaches_passes`]
    /// of [`machine_shapes`]).
    fn shares_runs(&self, index: usize) -> bool {
        let Some(setup) = self.job.setups.get(index) else {
            return false;
        };
        let ops = &setup.operations;
        self.job.machines_of(index).len() > 1
            && (0..ops.len()).any(|i| {
                ops.get(i).is_some_and(|o| o.enabled) && !reaches_passes(ops, i, machine_shapes)
            })
    }

    /// Whether a run of setup `name` for machine `machine` waits for one for
    /// another machine, in flight now, to take from it what the machine
    /// cannot change ([`Document::shares_runs`]).
    pub fn waits_for_another(&self, name: &str, machine: Option<&str>) -> bool {
        let (Some(index), Some(state)) = (self.setup_index(name), self.setups.get(name)) else {
            return false;
        };
        self.shares_runs(index)
            && self
                .job
                .machines_of(index)
                .into_iter()
                .any(|m| m != machine && state.run_for(m).running.is_some())
    }

    /// The first setup a run of setup `name` for machine `machine` starts
    /// from ([`Job::starts`]) that has no run to start from yet, by name, and
    /// where it stands: generating, never generated, out of date, stopped or
    /// failed, for the machine its run is taken for ([`start_machine`]). Not
    /// one that did not pass its checks: the setup starts from it all the
    /// same, and fails CC116 ([decision 0079]). `None` where every one has a
    /// run as it stands now, or the job refuses where it starts, or one of
    /// them has nothing to generate, so that there is nothing to wait for
    /// ([`Job::check_starts_generate`]): [`Document::cannot_generate`] says
    /// which.
    ///
    /// [decision 0079]: ../../../../docs/decisions/0079-material-beneath-the-top.md
    pub fn waits_for_start(&self, name: &str, machine: Option<&str>) -> Option<(String, Status)> {
        let index = self.setup_index(name)?;
        self.job.check_starts_generate(index).ok()?;
        let starts = self.job.starts(index).ok()?;
        starts.into_iter().find_map(|earlier| {
            let setup = &self.job.setups.get(earlier)?.name;
            let status = self.status_for(setup, start_machine(&self.job, earlier, machine));
            match status {
                Status::Verified | Status::Warnings | Status::Refused => None,
                Status::Running
                | Status::NotRun
                | Status::Stale
                | Status::Stopped
                | Status::Failed => Some((setup.clone(), status)),
            }
        })
    }

    /// The setup that setup `name` starts from, by a chain or itself, that
    /// has nothing to generate, none of its operations being turned on, so
    /// that `name` has nothing to start from and cannot be generated
    /// ([`Job::check_starts_generate`]), if one does: by name.
    pub fn starts_from_nothing(&self, name: &str) -> Option<String> {
        let index = self.setup_index(name)?;
        match self.job.check_starts_generate(index) {
            Err(JobError::StartHasNothing { from, .. }) => Some(from),
            _ => None,
        }
    }

    /// The runs a run of setup `index` for machine `machine` starts from:
    /// each setup it starts from ([`Job::starts`]), in the order they run,
    /// its last run for the machine [`start_machine`] gives. `None` while one
    /// has none ([`Document::waits_for_start`]); empty for a setup that
    /// starts from fresh blocks.
    pub fn start_runs(&self, index: usize, machine: Option<&str>) -> Option<Vec<Ran>> {
        let job = &self.job;
        job.starts(index)
            .ok()?
            .into_iter()
            .map(|earlier| {
                let setup = &job.setups.get(earlier)?.name;
                let run = self.setups.get(setup)?;
                let ran = run.run_for(start_machine(job, earlier, machine)).ran?;
                Some(ran.ran.clone())
            })
            .collect()
    }

    /// Start a run of setup `name` for machine `machine`, as the app sends
    /// it to its worker: keeping what still stands ([`Document::plans_for`]),
    /// reading what each tool meets, for what playback shows of it (decision
    /// 0056: it changes nothing the run makes), and given the runs of the
    /// setups it starts from ([`Document::start_runs`]). The run's number and
    /// the request; `None`, and nothing started, while it waits for a setup it
    /// starts from or its models are not all there. Whether it can be
    /// generated at all is [`Document::cannot_generate_for`]'s to say first.
    pub fn start_run(&mut self, name: &str, machine: Option<&str>) -> Option<(u64, Request)> {
        let index = self.setup_index(name)?;
        if self.waits_for_start(name, machine).is_some() {
            return None;
        }
        let from = self.start_runs(index, machine)?;
        let models = self.models_for_run(index)?;
        let arrangement = self.arrangement_for(index)?;
        let plans = self.plans_for(index, machine, None);
        // Its last run, where only what is read off it has changed.
        let again = self.keys_now(index, machine).and_then(|now| {
            let ran = &self.setups.get(name)?.run_for(machine).ran?.ran;
            reads_alone(&self.job, index, &now, ran).then(|| Box::new(ran.clone()))
        });
        let control = Control::new(self.setup(name).map_or(0, |s| s.operations.len()));
        control.read_chips();
        let seq = self.started_for(name, machine, control.clone(), &plans);
        let request = Request::Run {
            job: Box::new(self.job.clone()),
            setup: index,
            machine: machine.map(str::to_string),
            models,
            arrangement,
            plans,
            again,
            laid_out: self.laid_out_for_run(index),
            from,
            control,
        };
        Some((seq, request))
    }

    /// Whether a run of setup `name` for machine `machine` must wait, for a
    /// run of it for another machine ([`Document::waits_for_another`]) or of
    /// a setup it starts from ([`Document::waits_for_start`]).
    pub fn waits(&self, name: &str, machine: Option<&str>) -> bool {
        self.waits_for_another(name, machine) || self.waits_for_start(name, machine).is_some()
    }

    /// Note that setup `name` has been asked to be generated for machine
    /// `machine` once what it waits for has finished ([`Document::waits`]).
    pub fn generate_after(&mut self, name: &str, machine: Option<&str>) {
        let run = (name.to_string(), machine.map(str::to_string));
        if !self.waiting.contains(&run) {
            self.waiting.push(run);
        }
    }

    /// The runs asked for that waited and need wait no longer
    /// ([`Document::waits`]), taken out of those waiting: each a setup and a
    /// machine. One whose setup has since gone is dropped.
    pub fn waited_runs(&mut self) -> Vec<(String, Option<String>)> {
        let waiting = std::mem::take(&mut self.waiting);
        let (now, still): (Vec<_>, Vec<_>) = waiting
            .into_iter()
            .filter(|(name, _)| self.setup_index(name).is_some())
            .partition(|(name, machine)| !self.waits(name, machine.as_deref()));
        self.waiting = still;
        now
    }

    /// Where setup `name` stands, as generated for the machine it is shown
    /// for ([`Document::shown_machine`]).
    pub fn status(&self, name: &str) -> Status {
        let machine = self.shown_machine_of(name);
        self.status_for(name, machine.as_deref())
    }

    /// Where setup `name` stands for whichever of the machines it is
    /// generated for asks most to be looked at, and that machine, the one it
    /// is shown for where they stand alike: what its dot in the tree shows.
    /// Running while any run of it is.
    pub fn worst(&self, name: &str) -> (Option<String>, Status) {
        let shown = self.shown_machine_of(name);
        let machines = self.setup_index(name).map(|i| self.job.machines_of(i));
        machines
            .unwrap_or_default()
            .into_iter()
            .map(|m| (m, self.status_for(name, m)))
            .min_by_key(|(m, s)| (s.rank(), *m != shown.as_deref()))
            .map_or((None, Status::NotRun), |(m, s)| (m.map(str::to_string), s))
    }

    /// Where setup `name` stands, as generated for machine `machine`.
    pub fn status_for(&self, name: &str, machine: Option<&str>) -> Status {
        let Some(state) = self.setups.get(name) else {
            return Status::NotRun;
        };
        let run = state.run_for(machine);
        if run.running.is_some() {
            return Status::Running;
        }
        let index = self.setup_index(name);
        if let Some((keys, halt)) = run.halted
            && index.is_some_and(|i| self.read_stands(i, keys))
        {
            return match halt {
                Halt::Stopped => Status::Stopped,
                Halt::Failed { .. } => Status::Failed,
            };
        }
        let Some(ran) = run.ran else {
            return Status::NotRun;
        };
        let now = index.is_some_and(|i| self.read_stands(i, &ran.keys));
        // Anything changed, an operation that should run left out of it, or
        // not run to the end.
        let partial = !ran.ran.finished
            || ran
                .ran
                .result
                .operations
                .iter()
                .any(|o| o.made == Made::Skipped);
        if !now || partial {
            Status::Stale
        } else if !ran.ran.passed() {
            Status::Refused
        } else if ran.ran.to_look_at().warnings.is_empty() {
            Status::Verified
        } else {
            Status::Warnings
        }
    }

    /// Lay out setup `name` for drawing, if anything it depends on has changed.
    ///
    /// Returns how far everything drawn moved when only the work zero did: the
    /// setup is drawn measured from it, so a view kept on the part moves with it.
    pub fn refresh_ready(&mut self, name: &str) -> Option<DVec3> {
        let index = self.setup_index(name)?;
        let grain = self.grain_of(index);
        // Asked every frame, so compared in place and copied only when changed.
        if let Some(ready) = self.ready_now(index) {
            // What the stock is made of moves nothing: only the grain drawn on
            // it, where that is what changed.
            if ready.grain != grain {
                self.regrain(name, grain);
            }
            return None;
        }
        // While a sheet of it is being arranged, where its parts will stand is
        // not known: the setup drawn as made ready stays until it is.
        if !self.sheets_laid(index) {
            return None;
        }
        // A setup that starts from another stands on what its shown run left
        // (decision 0108); until there is one, on its blocks as bought.
        let stands_on = self.stands_on_run(index);
        let standing = stands_on.and_then(|ran| {
            let left = ran.result.left()?;
            standing_of(&self.job, index, &[left]).ok().flatten()
        });
        let laid_from = (
            self.ready_key(index)?,
            self.ready_models().map(|(n, k)| (n, k.clone())).collect(),
            stands_on.map(|ran| ran.keys.read()),
        );
        let meshes = self.bodies_of_setup(index);
        let prepare = |job: &Job| prepare_standing(job, index, &meshes, standing.as_deref());
        let prepared = match prepare(&self.job) {
            // A work zero picked on something no longer there: draw the part from
            // the model's own zero instead, without the axes, which would be a lie,
            // so it can be seen to pick again. The panel says what is wrong, and a
            // run refuses the setup until it is fixed. So too for one picked on a
            // model that does not stand once, which is no one place.
            Err(PrepareError::Feature(_) | PrepareError::NotOnce { .. }) => {
                let mut job = self.job.clone();
                if let Some(s) = job.setups.get_mut(index) {
                    s.origin = Origin::ModelOrigin {
                        offset: s.origin.offset(),
                    };
                }
                prepare(&job).map(|p| (p, false))
            }
            other => other.map(|p| (p, true)),
        };
        let mut outline = prepared
            .as_ref()
            .map(|(p, found)| outline(p, Zero::work(*found), grain))
            .unwrap_or_default();
        // Laid out as the job has it, its work zero found, from models as
        // loaded rather than stood in for: what a run may take.
        let stood_in = self.setup_stood_in(index);
        let exact = matches!(prepared, Ok((_, true))) && !stood_in;
        let overlap = matches!(prepared, Err(PrepareError::PlacesOverlap { .. }));
        let no_model = no_model(prepared.as_ref().err());
        let prepared = prepared
            .map(|(p, _)| Arc::new(p))
            .map_err(|e| e.to_string());
        let shadow_key = self.shadow_key(index)?;
        // The same models turned the same way cast the same shadow: a stock or
        // a work zero changed only moves it. Models stood in for are not
        // those models, and cast none.
        if let (Ok(p), Some(kept)) = (&prepared, self.kept_shadow(&shadow_key))
            && !stood_in
        {
            p.adopt_shadow(&kept);
        }
        if let Ok(p) = &prepared {
            outline.extend(tab_lines(&self.job, index, p));
        }
        let state = self.setup_state_mut(name);
        // Its places' ways up and positions, and its work zero on the bed.
        let laid = |p: &Prepared| {
            let places: Vec<_> = p
                .places
                .iter()
                .map(|q| (q.frame.orientation, q.position))
                .collect();
            (places, p.origin)
        };
        let before = state
            .ready
            .as_ref()
            .and_then(|l| l.prepared.as_ref().ok())
            .map(|p| laid(p));
        let after = prepared.as_ref().ok().map(|p| laid(p));
        state.ready = Some(Ready {
            laid_from: Some(laid_from),
            exact,
            stood_in,
            overlap,
            no_model,
            prepared,
            shadow_failed: None,
            shadow_key,
            outline,
            grain,
            outline_key: next_key(),
            key: next_key(),
            zero_said: None,
        });
        match (before, after) {
            (Some(b), Some(a)) if b.0 == a.0 && b.1 != a.1 => Some(b.1 - a.1),
            _ => None,
        }
    }

    /// Each setup made ready whose part's shadow should be cast, off the window's
    /// thread, and is not: by its key, with the setup laid out, to cast it on.
    /// What the view and the panel draw from the shadow (a silhouette
    /// boundary, what a tool cuts outside the part) waits for it rather than
    /// casting it while a frame is drawn, which for a large part takes a
    /// while. A setup with one being cast waits for it to finish before it
    /// asks for another.
    ///
    /// A layout shown alone wants its part's shadow only for its tabs, which
    /// are placed round it: nothing else drawn of it needs one.
    pub fn shadows_wanted(&self) -> Vec<(u64, Arc<Prepared>)> {
        let alone = self
            .alone
            .as_ref()
            .filter(|a| a.job().layouts.iter().any(|l| l.tabs.is_some()))
            .map(|a| &a.state);
        self.setups
            .values()
            .chain(alone)
            .filter(|s| s.casting.is_none())
            .filter_map(|s| {
                let ready = s.ready.as_ref()?;
                let prepared = ready.prepared.as_ref().ok()?;
                let wanted = prepared.cast_shadow().is_none()
                    && ready.shadow_failed.is_none()
                    && !ready.stood_in;
                wanted.then(|| (ready.key, prepared.clone()))
            })
            .collect()
    }

    /// A worker has started casting the shadow of the setup made ready keyed `key`.
    pub fn casting(&mut self, key: u64) {
        if let Some(state) = self
            .setups
            .values_mut()
            .chain(self.alone.as_mut().map(|a| &mut a.state))
            .find(|s| s.ready.as_ref().is_some_and(|l| l.key == key))
            && let Some(ready) = &state.ready
        {
            state.casting = Some((key, ready.shadow_key.clone()));
        }
    }

    /// The shadow of the setup made ready keyed `key` has been cast, and is `result`,
    /// in its setup's turned frame, or could not be, and why. Kept for any
    /// setup made ready or run of the same models turned the same way; the setup as made ready
    /// now, made again since it was asked for, takes it if it is one of those.
    /// Its setup may ask for another.
    ///
    /// Its tabs, placed round the part's outline, are drawn once it is cast.
    /// A layout shown alone takes its shadow, which is kept for no setup.
    pub fn cast(&mut self, key: u64, result: Result<Arc<Shadow>, String>) {
        let is_ours = |s: &SetupState| s.casting.as_ref().is_some_and(|(k, _)| *k == key);
        // The state casting it, with the job and setup its tabs are of, and
        // whether it is the layout shown alone.
        let (state, job, index, alone) = match self.setups.iter_mut().find(|(_, s)| is_ours(s)) {
            Some((name, state)) => {
                let index = self.job.setups.iter().position(|s| s.name == *name);
                (state, &self.job, index, false)
            }
            None => match self.alone.as_mut().filter(|a| is_ours(&a.state)) {
                Some(a) => {
                    let (job, state) = a.job_and_state();
                    (state, job, Some(0), true)
                }
                None => return,
            },
        };
        let Some((_, shadow_key)) = state.casting.take() else {
            return;
        };
        match result {
            Ok(turned) => {
                if let Some(ready) = state.ready.as_mut()
                    && ready.shadow_key == shadow_key
                    && !ready.stood_in
                    && let Ok(p) = &ready.prepared
                {
                    p.adopt_shadow(&turned);
                    let p = Arc::clone(p);
                    let lines = index.map(|i| tab_lines(job, i, &p)).unwrap_or_default();
                    if !lines.is_empty() {
                        ready.outline.retain(|o| o.kind != OutlineKind::Tab);
                        ready.outline.extend(lines);
                        ready.outline_key = next_key();
                    }
                }
                if alone {
                    return;
                }
                self.turned_shadows.retain(|(k, _)| *k != shadow_key);
                self.turned_shadows.push((shadow_key, turned));
                if self.turned_shadows.len() > KEPT_SHADOWS {
                    self.turned_shadows.remove(0);
                }
            }
            Err(why) => {
                if let Some(ready) = state.ready.as_mut()
                    && ready.key == key
                {
                    ready.shadow_failed = Some(why);
                }
            }
        }
    }

    /// What setup `index`'s part's shadow would be cast from now.
    fn shadow_key(&self, index: usize) -> Option<ShadowKey> {
        let setup = self.job.setups.get(index)?;
        let mut places = Vec::with_capacity(setup.places.len());
        for place in &setup.places {
            let layout = self.job.layout(&place.layout)?;
            // The parts the part is merged from, and only those: a part it
            // stands as material but does not machine casts nothing, so one
            // it takes to machining changes the key.
            places.push(PlaceShadow {
                orientation: place.orientation,
                position: place.position.map(f64::to_bits),
                models: setup
                    .machined(layout)
                    .into_iter()
                    .flat_map(|name| layout.parts_of(name))
                    .map(|(i, part)| {
                        let slot = self.part_slot(&layout.name, i, part);
                        // A part repeated stands where its body's box puts
                        // each copy, known once it is placed.
                        let bounds = || Some(slot?.model()?.bounds);
                        let stands = self
                            .stands_now(&layout.name, &part.model)
                            .map(|laid| part.stands(bounds, laid).into_owned());
                        (slot.map(ModelSlot::key).cloned(), stands)
                    })
                    .collect(),
            });
        }
        (!places.is_empty()).then_some(ShadowKey { places })
    }

    /// The shadow kept for `key`, if one is.
    fn kept_shadow(&self, key: &ShadowKey) -> Option<Arc<Shadow>> {
        self.turned_shadows
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, s)| Arc::clone(s))
    }

    /// The models and parts loaded, each with what it was loaded and placed
    /// as, then those drawn as stand-ins, each with what it stands in for:
    /// one that finishes loading, or is placed again, or stood in for
    /// otherwise, changes the setup made ready without changing the job.
    fn ready_models(&self) -> impl Iterator<Item = (SlotOf, &ModelKey)> {
        let models = self
            .models
            .iter()
            .filter(|(_, s)| s.model().is_some())
            .map(|(n, s)| (SlotOf::Model(n.clone()), s.key()));
        let parts = self
            .parts
            .iter()
            .filter(|(_, s)| s.model().is_some())
            .map(|((l, i), s)| (SlotOf::Part(l.clone(), *i), s.key()));
        models.chain(parts).chain(self.stand_in_keys())
    }

    /// Which way setup `index`'s stock's grain runs in its level, where the
    /// stock says and the setup looks down on it, as a run reads it: one way
    /// where every place lays it alike, else none, as no one way is drawn.
    fn grain_of(&self, index: usize) -> Option<DVec2> {
        let setup = self.job.setups.get(index)?;
        let along = self.job.grain_of(setup)?.direction();
        let mut each = setup.places.iter().map(|p| {
            Frame {
                orientation: p.orientation,
                origin: DVec3::ZERO,
            }
            .level(along)
        });
        let first = each.next()?;
        if each.all(|g| g == first) {
            first
        } else {
            None
        }
    }

    /// Setup `name` as made ready, drawn again with its grain along `grain`, all
    /// else as it was laid out.
    fn regrain(&mut self, name: &str, grain: Option<DVec2>) {
        let Some(index) = self.setup_index(name) else {
            return;
        };
        let Some(ready) = self.setups.get_mut(name).and_then(|s| s.ready.as_mut()) else {
            return;
        };
        if let Ok(p) = &ready.prepared {
            ready.outline = outline(p, Zero::work(ready.exact), grain);
            ready.outline.extend(tab_lines(&self.job, index, p));
            ready.outline_key = next_key();
        }
        ready.grain = grain;
    }

    /// Setup `index` as made ready, if it is laid out as it would be now.
    fn ready_now(&self, index: usize) -> Option<&Ready> {
        let setup = self.job.setups.get(index)?;
        self.setups.get(&setup.name)?.ready.as_ref().filter(|l| {
            l.laid_from
                .as_ref()
                .is_some_and(|(key, models, stands_on)| {
                    self.ready_key(index) == Some(*key)
                        && *stands_on == self.stands_on_run(index).map(|ran| ran.keys.read())
                        && models
                            .iter()
                            .map(|(n, k)| (n.clone(), k))
                            .eq(self.ready_models())
                })
        })
    }

    /// The run setup `index` is laid out standing on (decision 0108): that of
    /// the setup it names to start from, for the machine [`start_machine`]
    /// gives for the machine it is shown for. `None` for a setup that starts
    /// from fresh blocks, or while the one it starts from has no run.
    fn stands_on_run(&self, index: usize) -> Option<&Ran> {
        let job = &self.job;
        let earlier = *job.starts(index).ok()?.last()?;
        let setup = &job.setups.get(earlier)?.name;
        let machine = start_machine(job, earlier, self.shown_machine(index));
        Some(&self.setups.get(setup)?.run_for(machine).ran?.ran)
    }

    /// What a run of setup `index` can take of it laid out already: the setup
    /// as laid out, with whatever has been worked out from its part, where it
    /// is laid out as the job has it now; or else its part's shadow, kept
    /// from a setup made ready of the same models turned the same way.
    pub fn laid_out_for_run(&self, index: usize) -> LaidOut {
        let laid_out = self
            .ready_now(index)
            .filter(|l| l.exact)
            .and_then(|l| l.prepared.as_ref().ok());
        match laid_out {
            Some(prepared) => LaidOut::Prepared(Arc::clone(prepared)),
            None => self
                .turned_shadow(index)
                .map_or(LaidOut::Nothing, LaidOut::Shadow),
        }
    }

    /// The shadow kept for setup `index` as it would be laid out now, in its
    /// turned frame, if one is: for a run of it to take rather than cast.
    pub fn turned_shadow(&self, index: usize) -> Option<Arc<Shadow>> {
        self.kept_shadow(&self.shadow_key(index)?)
    }
}

/// What a setup waits for, said on hovering its bar in the dock: setup
/// `on`, which it starts from, standing at `status`
/// ([`Document::waits_for_start`]).
pub fn waiting_for(on: &str, status: Status) -> String {
    let stands = match status {
        Status::Running => "it is generating",
        Status::NotRun => "it has not been generated",
        Status::Stale => "it is out of date",
        Status::Stopped => "it was stopped",
        Status::Failed => "generating it failed",
        Status::Verified | Status::Warnings | Status::Refused => "it is generated",
    };
    format!("for '{on}', which it starts from: {stands}")
}

/// What the tree says beside a setup that cannot be generated because setup
/// `on`, which it starts from, has nothing to generate
/// ([`Document::starts_from_nothing`]); the footer and the panel say the
/// whole of why, as a run refuses it.
pub fn nothing_to_generate(on: &str) -> String {
    format!("'{on}' has nothing to generate")
}

/// Run `running` has started on `stage`, as of now.
fn progress(running: &mut Running, stage: Stage) {
    let now = Instant::now();
    match stage {
        Stage::Operation(i) => {
            if let Some(op) = running.ops.get_mut(i) {
                *op = Some((OpWork::Planning, now));
            }
        }
        Stage::Cutting(i) => {
            if let Some(op) = running.ops.get_mut(i) {
                // Since its work began, not since its turn came.
                let since = op.map_or(now, |(_, since)| since);
                *op = Some((OpWork::Cutting, since));
            }
        }
        Stage::Preparing | Stage::Verifying | Stage::Checking => {
            running.stage = (stage, now);
        }
    }
}

/// How many grain lines are drawn across a stock's longer side: enough to
/// read as grain, few enough to stay faint.
const GRAIN_LINES: f64 = 16.0;

/// Lines along `dir`, a unit vector in the level, across the underside of
/// `b`, evenly apart, [`GRAIN_LINES`] of them across its longer side. The
/// underside, not the top: under the part and the paths they are in nobody's
/// way, where on the top they lay over everything looked at.
fn grain_lines(b: &Aabb, dir: DVec2) -> Vec<(DVec3, DVec3)> {
    let (lo, hi) = (b.min.truncate(), b.max.truncate());
    let size = hi - lo;
    let gap = size.max_element() / GRAIN_LINES;
    if !(gap.is_finite() && gap > 0.0 && dir.is_finite()) {
        return Vec::new();
    }
    let across = dir.perp();
    let centre = (lo + hi) / 2.0;
    let reach = size.length() / 2.0;
    let half = camcraft_geom::steps::bounded_count((reach / gap).ceil());
    let mut out = Vec::new();
    for k in 0..=2 * half {
        let through = centre + across * ((f64::from(k) - f64::from(half)) * gap);
        // Where the line through it along `dir` is inside the block, along it.
        let (mut t0, mut t1) = (-reach, reach);
        for (p, d, l, h) in [
            (through.x, dir.x, lo.x, hi.x),
            (through.y, dir.y, lo.y, hi.y),
        ] {
            if d.abs() < 1e-12 {
                if p < l || p > h {
                    t1 = t0;
                }
                continue;
            }
            let (a, z) = ((l - p) / d, (h - p) / d);
            t0 = t0.max(a.min(z));
            t1 = t1.min(a.max(z));
        }
        if t1 - t0 > gap * 1e-3 {
            let at = |t: f64| (through + dir * t).extend(b.min.z);
            out.push((at(t0), at(t1)));
        }
    }
    out
}

/// The tabs the layouts setup `index` of `job` holds ask for, as `p` lays
/// them out, each drawn by its solid's edges, standing on the block under it
/// as the setup starts ([`SetupTabs::placed`]). None until the part's shadow
/// is cast, as they are placed round its outline, nor where they cannot be
/// placed.
fn tab_lines(job: &Job, index: usize, p: &Prepared) -> Vec<Outline> {
    if p.cast_shadow().is_none() {
        return Vec::new();
    }
    SetupTabs::placed(job, index, p)
        .map(|tabs| {
            tabs.bars()
                .iter()
                .flat_map(TabBar::edges)
                .map(|(a, b)| Outline {
                    a,
                    b,
                    kind: OutlineKind::Tab,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// How many sides a pin's circle is drawn with.
const PIN_SIDES: u32 = 32;

/// The dowel pins the setup bores the holes for or is located on, where it
/// does either (decision 0125): the line the block turns about, across the
/// stock's top, and each hole as a circle at the top and at its bottom,
/// joined at four points round it.
fn pin_lines(p: &Prepared) -> Vec<Outline> {
    let Some(pins) = &p.pins else {
        return Vec::new();
    };
    let line = |a: DVec3, b: DVec3| Outline {
        a,
        b,
        kind: OutlineKind::Pin,
    };
    let [a, b] = pins.line();
    let mut out = vec![line(a.extend(pins.top), b.extend(pins.top))];
    let r = 0.5 * pins.hole;
    for c in pins.centres().into_iter().flatten() {
        let at = |k: u32, z: f64| {
            let t = std::f64::consts::TAU * f64::from(k) / f64::from(PIN_SIDES);
            (c + r * DVec2::new(t.cos(), t.sin())).extend(z)
        };
        for z in [pins.top, pins.bottom] {
            out.extend((0..PIN_SIDES).map(|k| line(at(k, z), at(k + 1, z))));
        }
        out.extend(
            (0..4)
                .map(|q| q * PIN_SIDES / 4)
                .map(|k| line(at(k, pins.top), at(k, pins.bottom))),
        );
    }
    out
}

/// The stock's edges as it stands when the setup starts, its grain on its
/// underside where `grain` says which way it runs in the setup's level, each fixture's clearance round it at its top
/// ([`camcraft_view::fixtures::clearance_lines`]), its dowel pins
/// ([`pin_lines`]), and the zero marked as
/// `zero` says, sized to the stock.
fn outline(p: &Prepared, zero: Zero, grain: Option<DVec2>) -> Vec<Outline> {
    // The stock as it stands when the setup starts (decision 0108).
    let standing = p.standing_blocks();
    let edges = standing.iter().flat_map(box_edges).map(|(a, b)| Outline {
        a,
        b,
        kind: OutlineKind::Stock,
    });
    let grained = grain.into_iter().flat_map(|g| {
        standing
            .iter()
            .flat_map(move |s| grain_lines(s, g))
            .map(|(a, b)| Outline {
                a,
                b,
                kind: OutlineKind::Grain,
            })
    });
    let clear = camcraft_view::fixtures::clearance_lines(&p.fixtures)
        .into_iter()
        .map(|(a, b)| Outline {
            a,
            b,
            kind: OutlineKind::Fixture,
        });
    let mut out: Vec<Outline> = edges.chain(grained).chain(clear).collect();
    out.extend(pin_lines(p));
    let size = p.stock_bounds().extent().length();
    match zero {
        Zero::Unmarked => return out,
        Zero::Quiet => {
            // A cross through the zero, each arm both ways along an axis.
            let arm = (size * 0.03).clamp(2.0, 15.0);
            for axis in [DVec3::X, DVec3::Y, DVec3::Z] {
                out.push(Outline {
                    a: -axis * arm,
                    b: axis * arm,
                    kind: OutlineKind::Origin,
                });
            }
            return out;
        }
        Zero::Work => {}
    }
    let arm = (size * 0.12).clamp(5.0, 60.0);
    let arms = [
        (DVec3::X, OutlineKind::AxisX),
        (DVec3::Y, OutlineKind::AxisY),
        (DVec3::Z, OutlineKind::AxisZ),
    ];
    // Under every axis first, then the axes, then the zero itself over their
    // near ends: each is drawn over what came before it.
    let under = arms.map(|(axis, _)| (axis, OutlineKind::AxisUnder));
    for (axis, kind) in under.into_iter().chain(arms) {
        out.push(Outline {
            a: DVec3::ZERO,
            b: axis * arm,
            kind,
        });
    }
    for kind in [OutlineKind::ZeroUnder, OutlineKind::Zero] {
        out.push(Outline {
            a: DVec3::ZERO,
            b: DVec3::ZERO,
            kind,
        });
    }
    out
}
