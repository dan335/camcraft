//! One open job: the job as edited, as saved, its models as loaded, and what each
//! of its setups last ran to.
//!
//! Everything a tab holds is here, and nothing about how it is drawn, so the rules
//! (what counts as unsaved, what a rename carries with it, when a result is out of
//! date) are tested without a window.
//!
//! Setups are kept by name, not position, so reordering, undo and redo never hand
//! one setup's result to another. A result is out of date when anything it was run
//! from has changed since: the setup, the tools it uses, its stock or its models.
//! Its tools and machines that came from a library follow it ([`follow`]).
//!
//! The types a setup keeps that are not in the job are in [`setup_state`]; editing
//! the job is in [`edit`], its setups' fixtures in [`fixtures`]; running it, and
//! what came of a run, in [`run`].

mod alone;
mod arrange;
mod edit;
mod fixtures;
mod follow;
mod history;
mod layouts;
mod measures;
mod moves;
mod parts;
mod program_tools;
mod programs;
pub mod progress;
mod replace;
mod run;
mod setup_state;
mod several;
mod simulate;
mod stand_in;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests_fixtures;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests_hunt;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests_keys;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests_layouts;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests_measures;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests_moves;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests_posted_files;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests_program_tools;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests_programs;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests_progress;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests_regen;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests_replace;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests_several;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests_sheets;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests_shown;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests_simulate;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests_starts;
mod variables;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use camcraft_engine::arrange::{Arrangement, Outlines};
use camcraft_engine::setup::Bodies;
use camcraft_geom::bvh::MeshBvh;
use camcraft_job::{
    ExpressionFault, ExpressionOf, Job, Layout, LayoutPlace, LengthUnit, Machine, ModelDef, Shape,
    StockDef, StockSpec, Transform,
};
use camcraft_session::files::fs::{job_dir, named, relative_path, resolve};
use camcraft_session::{Model, SessionError, write_job};
use camcraft_toolpath::control::Control;

use crate::worker::DocId;

pub use alone::{Alone, Showing};
pub use arrange::{ArrangeKey, SheetNow};
pub use edit::{Load, ModelsFor, Wanted, is_stl, made_in};
pub use fixtures::{NewFixture, fixture_default};
use history::Step;
pub use layouts::{Given, not_duplicated, part_name};
pub use measures::ModelMeasures;
pub use moves::Carry;

use crate::undo::History;
pub use program_tools::{Loaded, ProgramTool};
pub use programs::{FileToLook, ProgramId, ProgramState, Ticket, default_file};
pub use replace::{At, NewNumber, NewTool, Replaced, Replacing, Speeds, cut_settings};
use run::waiting_for;
pub use run::{OpStatus, Status, nothing_to_generate};
pub use setup_state::{
    Halt, Look, OpWork, RanSetup, Ready, Running, SetupState, SetupView, Shown, Transport, op_bit,
    out_of_date, paths_fit, playing_back,
};
#[cfg(test)]
pub(crate) use tests::{load_all, opened_on, two_sides, with_pins, with_plate};
#[cfg(test)]
pub(crate) use tests_starts::{generate, generate_finely};
pub use variables::{Asking, UnitRefused, variable_text};

/// A number never handed out before, for telling uploads apart.
pub fn next_key() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// How much a log line matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// For the record.
    Info,
    /// Worth reading.
    Warn,
    /// Something failed.
    Error,
}

/// What a model was loaded from and where it was placed: when this changes, it
/// is loaded again, or only placed again when its file is the same. A model
/// as its job reads its file, turned and scaled as it says, is placed nowhere,
/// its transform the default; a part of a layout is placed where its
/// transform puts it, on top of that. Where its copies stand on
/// a sheet is not here: a sheet arranged again moves them, and never places
/// the body again ([`arrange`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelKey {
    /// The file, by the name that tells it from any other ([`named`]): a job
    /// saved elsewhere names it another way, and it is still the same file.
    /// Found from the job's path alone, since keys are made on the window's
    /// thread, every frame, and the file system may be a network share that
    /// is asleep and takes long to answer.
    pub path: PathBuf,
    /// How many times a person has chosen that file again for a model of the
    /// job ([`Document::locate_model`]): read anew each time, as it may hold
    /// another shape by now.
    again: u32,
    /// What the job makes, for a model that has no file: 0 for a box, or a
    /// shape's place in [`Shape::ALL`] counted from 1, then its sizes as
    /// bits, three at most, nothing after its last.
    pub made: Option<[u64; 4]>,
    /// What an STL's numbers mean.
    pub units: Option<LengthUnit>,
    /// Which body of its file it is, where it is one.
    pub body: Option<u32>,
    /// The machining tolerance it was tessellated for, as bits.
    pub tolerance: u64,
    /// The model's own turn, scale and origin, as its job reads its file,
    /// as bits: its rotation about X, Y and Z, its scale, then its origin
    /// ([`origin_key`]).
    pub own: [u64; 8],
    /// Its position, rotation and scale in its layout, as bits.
    pub transform: [u64; 9],
}

/// What [`ModelKey::own`] holds for `def`.
fn own_key(def: &ModelDef) -> [u64; 8] {
    let [x, y, z] = def.rotation.map(f64::to_bits);
    let [kind, a, b, c] = origin_key(def.origin);
    [x, y, z, def.scale.to_bits(), kind, a, b, c]
}

/// A model's origin as bits: none as its file has it; 1 then where along X,
/// Y and Z for a point of its box; 2 then the point's coordinates for a
/// point picked on it.
fn origin_key(origin: Option<camcraft_job::OwnOrigin>) -> [u64; 4] {
    use camcraft_job::{Along, OwnOrigin};
    let along = |a: Along| match a {
        Along::Min => 0,
        Along::Center => 1,
        Along::Max => 2,
    };
    match origin {
        None => [0; 4],
        Some(OwnOrigin::BoxPoint { x, y, z }) => [1, along(x), along(y), along(z)],
        Some(OwnOrigin::Point { at, .. }) => {
            let [a, b, c] = at.map(f64::to_bits);
            [2, a, b, c]
        }
    }
}

/// What [`ModelKey::made`] holds for `def`.
fn made_key(def: &ModelDef) -> Option<[u64; 4]> {
    let mut key = [0; 4];
    let sizes: Vec<f64> = match (def.box_size, def.shape) {
        (Some(size), _) => size.to_vec(),
        (None, Some(shape)) => {
            let kind = Shape::ALL.iter().position(|s| s.kind() == shape.kind())?;
            key[0] = u64::try_from(kind).ok()? + 1;
            shape.sizes().iter().map(|(_, v)| *v).collect()
        }
        (None, None) => return None,
    };
    for (k, v) in key.iter_mut().skip(1).zip(sizes) {
        *k = v.to_bits();
    }
    Some(key)
}

impl ModelKey {
    /// The key for `def` in a job in `dir`, at `tolerance`, as its file has
    /// it.
    pub fn of(dir: &Path, def: &ModelDef, tolerance: f64) -> Self {
        Self {
            // A box or a shape has no file.
            path: if def.is_made() {
                PathBuf::new()
            } else {
                named(&resolve(dir, &def.path))
            },
            again: 0,
            made: made_key(def),
            units: def.units,
            body: def.body,
            tolerance: tolerance.to_bits(),
            own: own_key(def),
            transform: transform_bits(&Transform::default()),
        }
    }

    /// Whether `other` is read from its file as this is, however either is
    /// turned, scaled and placed after: then one is had from the other by
    /// placing it again, never by reading the file again.
    pub fn same_read(&self, other: &Self) -> bool {
        Self {
            own: other.own,
            transform: other.transform,
            ..self.clone()
        } == *other
    }

    /// The key of the same file placed by `t`: a part's.
    #[must_use]
    pub fn placed(&self, t: &Transform) -> Self {
        Self {
            transform: transform_bits(t),
            ..self.clone()
        }
    }
}

/// `t`'s position, rotation and scale, as bits.
fn transform_bits(t: &Transform) -> [u64; 9] {
    let mut bits = [0; 9];
    for (b, v) in bits
        .iter_mut()
        .zip(t.position.iter().chain(&t.rotation).chain(&t.scale))
    {
        *b = v.to_bits();
    }
    bits
}

/// What a load fills: a model as its file has it, by name, or a part of a
/// layout placed elsewhere than its file puts it, by layout and its place in
/// the layout's list.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlotOf {
    /// A model, by name.
    Model(String),
    /// A part, by its layout's name and its place in the layout's list.
    Part(String, usize),
}

/// A model, as far as loading it has got.
#[derive(Debug, Clone)]
pub enum ModelSlot {
    /// On its way.
    Loading(ModelKey),
    /// Loaded, with the index picking casts rays against.
    Ready(ModelKey, Arc<Model>, Arc<MeshBvh>),
    /// Not loaded, and why; `missing` when the file is not where the job says.
    Failed {
        /// What was asked for.
        key: ModelKey,
        /// Why not.
        why: String,
        /// The file is not there.
        missing: bool,
    },
}

impl ModelSlot {
    fn key(&self) -> &ModelKey {
        match self {
            ModelSlot::Loading(k) | ModelSlot::Ready(k, ..) | ModelSlot::Failed { key: k, .. } => k,
        }
    }

    /// The model, if loaded.
    pub fn model(&self) -> Option<&Arc<Model>> {
        match self {
            ModelSlot::Ready(_, m, _) => Some(m),
            _ => None,
        }
    }

    /// The model and its picking index, if loaded.
    pub fn loaded(&self) -> Option<(&Arc<Model>, &Arc<MeshBvh>)> {
        match self {
            ModelSlot::Ready(_, m, bvh) => Some((m, bvh)),
            _ => None,
        }
    }
}

/// What is selected in the job's tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// The job itself.
    Job,
    /// The job's variables.
    Variables,
    /// One variable, by name.
    Variable(String),
    /// The models group.
    Models,
    /// One model, by name: a shape, a file or a box.
    Model(String),
    /// The layouts group.
    Layouts,
    /// One layout, by name.
    Layout(String),
    /// One stock of a layout: the layout's name and the stock's.
    Stock(String, String),
    /// One part of a layout: the layout's name and the part's place in its
    /// list ([decision 0114]).
    ///
    /// [decision 0114]: ../../../../docs/decisions/0114-a-model-in-a-layout-more-than-once.md
    Part(String, usize),
    /// The setups group.
    Setups,
    /// One setup, by name.
    Setup(String),
    /// One operation: its setup's name and its place in it.
    Operation(String, usize),
    /// One fixture: its setup's name and its own. Its setup's panel shows
    /// it, on the Fixtures tab.
    Fixture(String, String),
    /// The NC programs group.
    Programs,
    /// One of the job's machines, by name.
    Machine(String),
    /// One program: its machine's name, and the setup it cuts.
    Program(String, String),
}

/// How long the job stays as it is before editing counts as settled.
const SETTLED: std::time::Duration = std::time::Duration::from_millis(300);

/// As [`SETTLED`], while a field is still being typed in or dragged.
const SETTLED_TYPING: std::time::Duration = std::time::Duration::from_millis(1500);

/// One open job.
#[derive(Debug)]
pub struct Document {
    /// Tells this job's work from any other's.
    pub id: DocId,
    /// Where it is saved; `None` until it is.
    pub path: Option<PathBuf>,
    /// The job as edited.
    pub job: Job,
    saved: Job,
    /// The job when last checkpointed, and what came before and after it.
    checkpoint: Job,
    history: History<Step>,
    /// Its models, by name, each as its file has it, as far as loading has
    /// got.
    pub models: BTreeMap<String, ModelSlot>,
    /// Its layouts' parts placed elsewhere than their files put them, by
    /// layout and place in its list, as far as placing has got: one model
    /// may stand otherwise at each part of it ([decision 0091], [decision
    /// 0114]).
    ///
    /// [decision 0091]: ../../../../docs/decisions/0091-layouts.md
    /// [decision 0114]: ../../../../docs/decisions/0114-a-model-in-a-layout-more-than-once.md
    pub parts: BTreeMap<(String, usize), ModelSlot>,
    /// Parts being placed again, by layout and place in its list, with where
    /// to: each still shown where it was until it is.
    placing: BTreeMap<(String, usize), ModelKey>,
    /// Models being read or turned again, by name, with what as: each still
    /// shown as it was until it is.
    reading: BTreeMap<String, ModelKey>,
    /// How many times each file has been chosen again ([`ModelKey::again`]).
    chosen_again: BTreeMap<PathBuf, u32>,
    /// What models and parts are drawn as while they are placed again: each
    /// loaded one moved from where it was placed to where the job puts it
    /// now ([`stand_in`]).
    stand_ins: BTreeMap<SlotOf, stand_in::StandIn>,
    /// Each model turned or placed again since it was measured, as it was
    /// measured: what its panel shows of its measures until it is measured
    /// again as it now stands ([`Document::measures_of`]).
    measured_before: BTreeMap<String, Arc<Model>>,
    /// Models whose measures were asked for, by name, with what each was
    /// loaded as and how far measuring it has got ([`measures`]).
    measuring: BTreeMap<String, (ModelKey, measures::Measuring)>,
    /// Its setups' state, by name.
    pub setups: BTreeMap<String, SetupState>,
    /// What the stages of every setup's operations' work are kept in, each
    /// under the key of what it was made from, for a later run to be handed
    /// (decision 0127): one for the job, bounded.
    pub(super) keep: Arc<camcraft_toolpath::keep::Keep>,
    /// What is selected in its tree: changed only through
    /// [`Document::select`], which keeps the view with it.
    pub selection: Selection,
    /// The rows selected beside it, where several are ([`several`]).
    several: several::Several,
    /// The setup in hand: the one the view shows, or, while a layout or a
    /// model is shown alone, the one it showed last. What the Setup and Add
    /// menus, the checks and models added act on; what the view shows is
    /// [`Document::showing`].
    pub active: Option<String>,
    /// What the view shows, as last selected ([`alone`]): kept while
    /// something with no shape is selected.
    shown: Option<Showing>,
    /// The operation of the setup shown that the view shows alone, where
    /// one was selected last.
    shown_op: Option<usize>,
    /// The layout or model shown alone, laid out ([`alone`]).
    pub alone: Option<Alone>,
    /// How each layout or model shown alone before was looked at, for when
    /// it is shown again.
    alone_views: Vec<(Showing, SetupView)>,
    /// Whether the job is simulated ([`simulate`]): the job's, not a
    /// setup's, and not saved.
    simulate: bool,
    /// What has happened, for the log.
    pub log: Vec<(Level, String)>,
    /// Missing models have been asked about.
    pub asked_missing: bool,
    /// Runs asked for so far, to tell the latest.
    seq: u64,
    /// Runs asked for, each a setup and a machine, that wait for a run of
    /// the same setup for another machine to finish, to take from it what
    /// the machine cannot change, or for the setups it starts from to be
    /// generated ([`Document::waits`]).
    waiting: Vec<(String, Option<String>)>,
    /// Parts' shadows from above, each in its setup's turned frame, by what
    /// they were cast from, the latest last: a setup made ready or a run of the same
    /// models turned the same way takes one rather than casting it again,
    /// whatever its stock or work zero ([`run::ShadowKey`]).
    turned_shadows: Vec<(run::ShadowKey, Arc<camcraft_geom::shadow::Shadow>)>,
    /// The job as last seen, and when it last changed: what tells whether
    /// editing has settled ([`Document::settled`]).
    seen: Job,
    /// The job each run's checks last said its programs of
    /// ([`Document::check_programs`]): none where a run or a post's profile
    /// has come since.
    programs_checked: Option<Job>,
    edited_at: std::time::Instant,
    /// The job as its expressions were last worked out, and those that could
    /// not be ([`Document::work_out_expressions`]).
    worked_out: Job,
    expression_faults: Vec<ExpressionFault>,
    /// Its sheets arranged, each by what it was made from, the latest last;
    /// or why one ended without an answer ([`arrange`]).
    arrangements: Vec<(arrange::ArrangeKey, Result<Arc<Arrangement>, String>)>,
    /// The arrangement being worked out: which it is, what it is made from,
    /// and what stops it.
    arranging: Option<(u64, arrange::ArrangeKey, Control)>,
    /// Its sheets' parts' outlines, kept for each arrangement to lay rather
    /// than cast again.
    outlines: Outlines,
    /// A reading of the Analyze tab kept to compare others with: it outlives
    /// runs and edits, is never saved in the job, and goes when the document
    /// closes or it is dropped.
    pub kept: Option<crate::analyze::Kept>,
    /// What it keeps of its machines' programs that is not in the job.
    posting: programs::Kept,
    /// Whether its libraries' not being read has been said.
    unread: follow::Unread,
    /// A question waiting on an answer before an edit is made: deleting a
    /// variable formulas read.
    pub asking: Option<Asking>,
    /// The keys of what each setup is made from now, made once until
    /// something they are made from changes ([`run::StageMemo`]).
    stages: std::sync::Mutex<run::StageMemo>,
}

impl Document {
    /// Layout `layout`'s parts loaded, by place, as the engine takes them:
    /// each its body, placed where the layout puts it, and where its copies
    /// stand, as its sheet is laid now, or was last while it is arranged
    /// again; and every model loaded as its file has it, for fixtures. A part
    /// on a sheet never laid stands nowhere yet, and is left out.
    pub fn bodies_of(&self, layout: &str) -> Bodies<'_> {
        let parts = self.job.layout(layout).map_or(&[][..], |l| &l.parts);
        Bodies::default()
            .and_standing(
                layout,
                parts.iter().enumerate().filter_map(|(i, p)| {
                    let (_, body, bounds) = self.drawn_part(layout, i, p)?;
                    let stands = self.part_stands_shown(layout, p, bounds)?;
                    Some((i, p.model.as_str(), body, stands))
                }),
            )
            .with_files(
                self.models
                    .iter()
                    .filter_map(|(n, slot)| Some((n.as_str(), slot.model()?.file.as_ref()))),
            )
    }

    /// Setup `index`'s parts loaded, as [`Document::bodies_of`] has each
    /// layout's, for every layout it holds at any of its places.
    pub fn bodies_of_setup(&self, index: usize) -> Bodies<'_> {
        let layouts = self
            .job
            .setups
            .get(index)
            .map(|s| self.job.layouts_of(s))
            .unwrap_or_default();
        let mut bodies = Bodies::default();
        for l in layouts {
            bodies = bodies.and_standing(
                &l.name,
                l.parts.iter().enumerate().filter_map(|(i, p)| {
                    let (_, body, bounds) = self.drawn_part(&l.name, i, p)?;
                    let stands = self.part_stands_shown(&l.name, p, bounds)?;
                    Some((i, p.model.as_str(), body, stands))
                }),
            );
        }
        bodies.with_files(
            self.models
                .iter()
                .filter_map(|(n, slot)| Some((n.as_str(), slot.model()?.file.as_ref()))),
        )
    }

    /// A new, empty job: one layout with one stock around whatever models are
    /// added, and one setup holding it, its formulas' bare numbers in `unit`,
    /// the one the app shows; and, where it is given `machine`, a machine and
    /// its name, the setup cut on it. Given none, the job has no program until
    /// a machine is chosen.
    pub fn untitled(id: DocId, unit: LengthUnit, machine: Option<(&str, &Machine)>) -> Self {
        let mut job = Job {
            unit,
            tolerance: camcraft_job::starting::TOLERANCE.of(unit),
            ..Job::default()
        };
        job.layouts.push(new_layout("Layout 1", "Stock 1", unit));
        let mut setup = edit::fresh_setup("Setup 1");
        setup.places = vec![LayoutPlace::of("Layout 1")];
        job.setups.push(setup);
        // In the job from the start, so a new job has nothing to save or undo.
        if let Some((name, machine)) = machine {
            job.machines.push(camcraft_job::JobMachine {
                files: programs::files_with(&machine.post, None),
                programs: vec![camcraft_job::Program::new("Setup 1")],
                ..camcraft_job::JobMachine::new(name, machine.clone())
            });
        }
        let mut doc = Self::opened(id, None, job);
        // A new job's first step is a model: Models selected, its panel
        // says there are none yet and offers to add them.
        doc.select(Selection::Models);
        doc
    }

    /// A job read from `path`, or new when `path` is `None`.
    ///
    /// The numbers its tools are given are kept in it from here on
    /// ([`Job::keep_tool_numbers`]), which leaves it saved: the file as it is
    /// gives the same ones.
    pub fn opened(id: DocId, path: Option<PathBuf>, mut job: Job) -> Self {
        job.keep_tool_numbers();
        let active = job.setups.first().map(|s| s.name.clone());
        let selection = active.clone().map_or(Selection::Job, Selection::Setup);
        Self {
            id,
            path,
            saved: job.clone(),
            checkpoint: job.clone(),
            seen: job.clone(),
            programs_checked: None,
            edited_at: std::time::Instant::now(),
            job,
            history: History::default(),
            models: BTreeMap::new(),
            parts: BTreeMap::new(),
            placing: BTreeMap::new(),
            reading: BTreeMap::new(),
            chosen_again: BTreeMap::new(),
            stand_ins: BTreeMap::new(),
            measured_before: BTreeMap::new(),
            measuring: BTreeMap::new(),
            setups: BTreeMap::new(),
            keep: Arc::default(),
            shown: active.clone().map(Showing::Setup),
            shown_op: None,
            selection,
            several: several::Several::default(),
            active,
            alone: None,
            alone_views: Vec::new(),
            simulate: false,
            log: Vec::new(),
            asked_missing: false,
            seq: 0,
            waiting: Vec::new(),
            turned_shadows: Vec::new(),
            worked_out: Job::default(),
            expression_faults: Vec::new(),
            arrangements: Vec::new(),
            arranging: None,
            outlines: Outlines::default(),
            kept: None,
            posting: programs::Kept::default(),
            unread: follow::Unread::default(),
            asking: None,
            stages: std::sync::Mutex::default(),
        }
    }

    /// Work out the job's expressions into their settings where it has
    /// changed since they last were, as each frame does before anything reads
    /// them: so a setting follows its tool, and what it reads, as soon as they
    /// change. What could not be worked out is kept for its panel
    /// ([`Document::expression_faults`]). The operations boring pin holes
    /// are kept to the setups located on them first, as each frame keeps
    /// them (decision 0125): one added, taken away or given a tool as the
    /// pins ask.
    pub fn work_out_expressions(&mut self) {
        self.job.keep_pin_holes();
        if !self.job.has_expressions() {
            // Worked out afresh if they come back, as by undoing.
            self.expression_faults.clear();
            self.worked_out = Job::default();
            return;
        }
        if self.job != self.worked_out {
            self.expression_faults = self.job.work_out_expressions();
            self.worked_out = self.job.clone();
        }
    }

    /// Why each formula of `of` (a variable, a model, a stock, a setup or an
    /// operation) that cannot be worked out cannot, by setting: one setting,
    /// empty, for a variable, whose formula it is.
    pub fn faults_of(&self, of: &ExpressionOf) -> Vec<(String, String)> {
        self.expression_faults
            .iter()
            .filter(|f| f.of == *of)
            .map(|f| (f.setting.clone(), f.message.clone()))
            .collect()
    }

    /// Why the first of `of`'s formulas that cannot be worked out cannot, as
    /// a line: for the tree to say beside what it marks.
    pub fn first_fault(&self, of: &ExpressionOf) -> Option<String> {
        let f = self.expression_faults.iter().find(|f| f.of == *of)?;
        Some(if f.setting.is_empty() {
            f.message.clone()
        } else {
            format!("{}: {}", f.setting, f.message)
        })
    }

    /// The name of its file, without the extension: none before it is saved.
    pub fn job_name(&self) -> Option<String> {
        self.path.as_deref().and_then(stem_of)
    }

    /// The name on its tab.
    pub fn title(&self) -> String {
        self.job_name().unwrap_or_else(|| "Untitled".into())
    }

    /// Whether it has changed since it was saved.
    pub fn dirty(&self) -> bool {
        self.job != self.saved
    }

    /// The folder its relative paths start from.
    pub fn dir(&self) -> PathBuf {
        self.path
            .as_deref()
            .map_or_else(|| std::env::current_dir().unwrap_or_default(), job_dir)
    }

    /// Say something in the log.
    pub fn note(&mut self, level: Level, text: impl Into<String>) {
        self.log.push((level, text.into()));
    }

    // ---- saving and undo ------------------------------------------------------

    /// Save to `path`, as it is named: model paths made relative to it, tools no
    /// operation uses dropped, and the numbers machines give them with them,
    /// written whole or not at all. A name chosen
    /// without the job extension is given it before this, where the person can
    /// be asked about a file of that name ([`crate::file_dialog::save_target`]).
    ///
    /// Saved as another file than the one it was read from or last saved
    /// to, it is another job from then on, which has posted nothing
    /// ([decision 0112]): the file it was keeps its record of the programs
    /// it wrote, and this one records none, so its programs are not
    /// posted yet, and posting them asks before a program of the job it was
    /// copied from is replaced.
    ///
    /// [decision 0112]: ../../../../docs/decisions/0112-a-job-knows-the-files-it-wrote.md
    pub fn save_to(&mut self, path: &Path) -> Result<(), SessionError> {
        let path = path.to_path_buf();
        let new_dir = job_dir(&path);
        let old_dir = self.dir();
        let another = self.path.as_ref().is_some_and(|was| {
            camcraft_session::files::fs::real(was) != camcraft_session::files::fs::real(&path)
        });
        let mut job = self.job.clone();
        if another {
            for s in job.machines.iter_mut().flat_map(|o| &mut o.programs) {
                s.forget_posted();
            }
        }
        rebase(&mut job, &old_dir, &new_dir);
        // Named for the job where they are named as the app names them, once
        // it has a name, and again under another; not a file already posted.
        let was = self.job_name();
        let now = stem_of(&path);
        if self.path.is_none() || another {
            let (from, to) = ((was.as_deref(), None), (now.as_deref(), None));
            programs::follow_names(&mut job, from, to, |s| s.posted.is_none());
        }
        let used = self.used_tools();
        job.tools.retain(|name, _| used.contains(name));
        for m in job.specs_mut() {
            m.tool_numbers.retain(|name, _| used.contains(name));
            m.given_numbers.retain(|name, _| used.contains(name));
        }
        write_job(&path, &job)?;
        if another {
            self.forget_posted();
        }
        if self.path.is_none() || another {
            for step in self.history.steps_mut() {
                let (from, to) = ((was.as_deref(), None), (now.as_deref(), None));
                programs::follow_names(&mut step.job, from, to, |s| s.posted.is_none());
            }
        }
        // Everything kept from before finds its files from the new folder too:
        // the edits to undo and redo, and the jobs each setup ran from. What
        // each ran and was laid out from is kept by keys, which hold no path
        // ([`camcraft_session::runs::stage`]), so none reads as changed.
        if old_dir != new_dir {
            for j in self.history.steps_mut() {
                rebase(&mut j.job, &old_dir, &new_dir);
            }
            for state in self.setups.values_mut() {
                if let Some(ran) = &mut state.ran {
                    rebase(&mut ran.job, &old_dir, &new_dir);
                }
                if let Some(running) = &mut state.running {
                    rebase(&mut running.job, &old_dir, &new_dir);
                }
            }
        }
        // The keys are unchanged, since each still resolves to the same file,
        // which is what a key holds ([`ModelKey::path`]).
        self.job = job.clone();
        self.checkpoint = job.clone();
        self.saved = job;
        self.path = Some(path);
        Ok(())
    }

    /// How long until editing settles, as of `now`: zero once it has, the job
    /// unchanged for a moment, or for longer while a field is still being
    /// typed in or dragged (`editing`), as a value typed and left in its field
    /// is. What a setup is generated by itself after, so a run is not started
    /// at every keystroke.
    pub fn until_settled(&mut self, now: std::time::Instant, editing: bool) -> std::time::Duration {
        if self.job != self.seen {
            self.seen = self.job.clone();
            self.edited_at = now;
        }
        let quiet = if editing { SETTLED_TYPING } else { SETTLED };
        quiet.saturating_sub(now.saturating_duration_since(self.edited_at))
    }

    /// Note an edit as finished: what the job was before it becomes one undo,
    /// named for what changed. What the edit's expressions make of it is
    /// worked out first and is part of it, not a step of its own, which
    /// undoing would only see worked out again; so are the numbers a machine
    /// gives a tool new to it.
    pub fn checkpoint(&mut self) {
        self.work_out_expressions();
        if self.job != self.checkpoint {
            self.job.keep_tool_numbers();
            let change = history::change(&self.checkpoint, &self.job);
            let before = std::mem::replace(&mut self.checkpoint, self.job.clone());
            self.history.record(Step {
                job: before,
                change,
            });
        }
    }

    /// Note the edit since the last as one step to undo called `what`, shown
    /// at `at`: for a command whose own name says more than the two jobs'
    /// difference would, as a stock moved to another layout is one move, not
    /// a stock deleted from one layout and added to another. What was edited
    /// before the command is a step of its own, taken first
    /// ([`Document::checkpoint`]).
    pub(super) fn step_called(&mut self, what: String, at: Option<Selection>) {
        self.work_out_expressions();
        if self.job != self.checkpoint {
            let before = std::mem::replace(&mut self.checkpoint, self.job.clone());
            self.history.record(Step {
                job: before,
                change: history::Change {
                    what,
                    at: at.map(|selection| history::Place {
                        selection,
                        setting: None,
                    }),
                },
            });
        }
    }

    /// What undoing would undo, as the menu names it, if anything: the edit
    /// not finished yet, or the last that was.
    pub fn undo_name(&self) -> Option<String> {
        if self.job != self.checkpoint {
            return Some(history::change(&self.checkpoint, &self.job).what);
        }
        self.history.last_undo().map(|s| s.change.what.clone())
    }

    /// What redoing would redo, if anything.
    pub fn redo_name(&self) -> Option<String> {
        self.history.last_redo().map(|s| s.change.what.clone())
    }

    /// Undo the last edit, and show where it was: it is selected, and the
    /// setting it changed, if it was one, is given for its tab to be shown.
    pub fn undo(&mut self) -> Option<String> {
        self.checkpoint();
        let step = self.history.undo()?;
        let was = std::mem::replace(&mut self.job, step.job);
        self.moved(&was);
        let setting = self.show_where(&was);
        self.history.undone(Step {
            job: was,
            change: step.change,
        });
        setting
    }

    /// Redo the last undone edit, and show where it was, as [`Document::undo`].
    pub fn redo(&mut self) -> Option<String> {
        let step = self.history.redo()?;
        let was = std::mem::replace(&mut self.job, step.job);
        self.moved(&was);
        let setting = self.show_where(&was);
        self.history.redone(Step {
            job: was,
            change: step.change,
        });
        setting
    }

    /// The job has just gone from `was` to what it is by undoing or
    /// redoing: what was run follows its setups through renames.
    fn moved(&mut self, was: &Job) {
        self.several_gone();
        self.follow_renames(was);
        self.follow_parts(was);
        self.checkpoint = self.job.clone();
    }

    /// Select where the job changed from `was` to what it is, in the job as
    /// it is now, and say the setting, if it was one.
    fn show_where(&mut self, was: &Job) -> Option<String> {
        let setting = history::change(was, &self.job).at.and_then(|at| {
            self.select(at.selection);
            at.setting
        });
        self.tidy_selection();
        setting
    }

    /// Carry each setup's state, the view's and the selection's to its name now,
    /// when the job has just gone from `was` to what it is by renaming it: a
    /// rename undone or redone keeps what the setup ran, as the rename did.
    /// A setup is taken to be renamed where one in the same place has a name the
    /// other job does not have, so setups reordered keep theirs.
    fn follow_renames(&mut self, was: &Job) {
        if was.setups.len() != self.job.setups.len() {
            return;
        }
        let named = |job: &Job, name: &str| job.setups.iter().any(|s| s.name == name);
        let renames: Vec<(String, String)> = was
            .setups
            .iter()
            .zip(&self.job.setups)
            .filter(|(from, to)| {
                from.name != to.name && !named(&self.job, &from.name) && !named(was, &to.name)
            })
            .map(|(from, to)| (from.name.clone(), to.name.clone()))
            .collect();
        for (from, to) in renames {
            if let Some(state) = self.setups.remove(&from) {
                self.setups.insert(to.clone(), state);
            }
            if self.active.as_deref() == Some(from.as_str()) {
                self.active = Some(to.clone());
            }
            self.rename_shown(&Showing::Setup(from.clone()), Showing::Setup(to.clone()));
            self.selection = match &self.selection {
                Selection::Setup(s) if *s == from => Selection::Setup(to),
                Selection::Operation(s, i) if *s == from => Selection::Operation(to, *i),
                Selection::Fixture(s, f) if *s == from => Selection::Fixture(to, f.clone()),
                Selection::Program(o, s) if *s == from => Selection::Program(o.clone(), to),
                other => other.clone(),
            };
        }
    }

    /// Keep the selection and the view on things that still exist.
    pub fn tidy_selection(&mut self) {
        let setups: Vec<&str> = self.job.setups.iter().map(|s| s.name.as_str()).collect();
        let ok = match &self.selection {
            Selection::Model(m) => self.job.model(m).is_some(),
            Selection::Layout(l) => self.job.layout(l).is_some(),
            Selection::Stock(l, s) => self.job.layout(l).is_some_and(|l| l.stock(s).is_some()),
            Selection::Part(l, i) => self.job.layout(l).is_some_and(|l| *i < l.parts.len()),
            Selection::Setup(s) => setups.contains(&s.as_str()),
            Selection::Operation(s, i) => self.operation(s, *i).is_some(),
            Selection::Fixture(s, f) => self
                .setup(s)
                .is_some_and(|s| s.fixtures.iter().any(|x| x.name == *f)),
            Selection::Machine(m) => self.machine(m).is_some(),
            Selection::Program(m, s) => self.job.program(m, s).is_some(),
            _ => true,
        };
        if !ok {
            self.selection = Selection::Job;
        }
        if self.active.as_deref().is_none_or(|a| !setups.contains(&a)) {
            self.active = setups.first().map(|s| (*s).to_string());
        }
        self.setups
            .retain(|name, _| setups.contains(&name.as_str()));
        self.tidy_shown();
    }
}

/// The name of the file at `path`, without its extension.
fn stem_of(path: &Path) -> Option<String> {
    path.file_stem().map(|s| s.to_string_lossy().into_owned())
}

/// `job`'s paths, found from `from`, written from `to`: its models' files, its
/// machines' profiles that are files rather than built in, found from the
/// job's folder, and the folders its programs are written into.
fn rebase(job: &mut Job, from: &Path, to: &Path) {
    // A box or a shape has no file to find.
    for m in job.models.iter_mut().filter(|m| !m.is_made()) {
        m.path = moved(&m.path, from, to);
    }
    for m in job.specs_mut() {
        m.post = moved_post(&m.post, from, to);
    }
    for s in job.machines.iter_mut().flat_map(|o| &mut o.programs) {
        if let Some(folder) = &mut s.folder {
            *folder = moved(folder, from, to);
        }
    }
}

/// `path`, found from `from`, written from `to`.
fn moved(path: &str, from: &Path, to: &Path) -> String {
    relative_path(to, &resolve(from, path))
}

/// A machine's profile, `post`, moved as [`moved`] moves a path when it names
/// a file found from the job's folder, and as it is when it names one built
/// in or a file by where it is on the computer, as a machine of the machine
/// library does, which the job's copy keeps as the library has it.
fn moved_post(post: &str, from: &Path, to: &Path) -> String {
    if camcraft_session::is_builtin_post(post) || post.is_empty() || Path::new(post).is_absolute() {
        post.to_string()
    } else {
        moved(post, from, to)
    }
}

/// A layout called `name` holding no part yet, with one stock called `stock`
/// around whatever parts it is given, as a job in `unit` starts one
/// ([`StockSpec::starting`]).
fn new_layout(name: &str, stock: &str, unit: LengthUnit) -> Layout {
    let mut layout = Layout::new(name);
    layout.stocks.push(StockDef {
        expressions: Default::default(),
        name: stock.into(),
        material: None,
        spec: StockSpec::starting(unit),
    });
    layout
}

/// A name not in `taken`. Setups, layouts and stocks count from one ("Setup
/// 1", "Setup 2"); anything else keeps `base` until it is taken ("rough",
/// "rough 2").
fn free<'a>(base: &str, taken: impl Iterator<Item = &'a str>) -> String {
    let taken: Vec<&str> = taken.collect();
    let counted = matches!(base, "Setup" | "Stock" | "Layout");
    (1..)
        .map(|n| {
            if n == 1 && !counted {
                base.to_string()
            } else {
                format!("{base} {n}")
            }
        })
        .find(|n| !taken.contains(&n.as_str()))
        .unwrap_or_else(|| base.to_string())
}

/// `to`, trimmed, if it can name a `what` among `names` in place of `from`.
pub(crate) fn checked_name<'a>(
    to: &str,
    what: &str,
    mut names: impl Iterator<Item = &'a str>,
    from: &str,
) -> Result<String, String> {
    let a = if what.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    let to = to.trim();
    if to.is_empty() {
        return Err(format!("{a} {what} needs a name"));
    }
    if to != from && names.any(|n| n == to) {
        return Err(format!("there is already {a} {what} called '{to}'"));
    }
    Ok(to.to_string())
}

/// Where the item at `k` ends up when the one at `from` is moved to `to`.
fn moved_index(k: usize, from: usize, to: usize) -> usize {
    if k == from {
        to
    } else if from < k && k <= to {
        k - 1
    } else if to <= k && k < from {
        k + 1
    } else {
        k
    }
}

/// Move item `i` by `by` places, within the list; where it ended up.
fn shift<T>(items: &mut [T], i: usize, by: isize) -> Option<usize> {
    let to = i.checked_add_signed(by)?;
    if to >= items.len() || i >= items.len() {
        return None;
    }
    items.swap(i, to);
    Some(to)
}
