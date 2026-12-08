//! Running a job's setups, and what came of it: what a run needs and what it does
//! with each operation, where each setup and operation stands, and each setup laid
//! out for drawing.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use camcraft_core::arrange::{Arrangement, Stand};
use camcraft_core::control::{Control, share};
use camcraft_core::job::{
    FixtureDef, Grain, Job, JobError, Machine, ModelDef, Operation, Origin, Setup, StockDef,
    StockSpec, ToolSpec,
};
use camcraft_core::run::{
    Kept, Made, OperationResult, Plan, Stage, grain_shapes, machine_shapes, reaches_passes,
    reaches_paths,
};
use camcraft_core::setup::frame::{Frame, Orientation};
use camcraft_core::setup::{PrepareError, Prepared, prepare};
use camcraft_geom::mesh::Aabb;
use camcraft_geom::shadow::Shadow;
use camcraft_session::stage::{self, Key, SetupKeys};
use camcraft_session::{LaidOut, Model, Models, Ran, SessionError, check_runnable, start_machine};
use camcraft_sim::stock::PackedStock;
use glam::{DVec2, DVec3};

use super::{
    Document, Halt, Layout, Level, ModelKey, ModelSlot, OpWork, RanSetup, Running, Selection,
    SetupState, next_key,
};
use crate::playback::transport::marks;
use crate::view::scene::{Scene, box_edges};
use crate::view::viewport::{Highlight, Outline, OutlineKind};
use crate::worker::Request;

/// A model as a setup is made from it: as defined, as loaded, and where its
/// copies stand ([`Document::stands_now`]), `None` while that is being worked
/// out.
type ModelSource = (ModelDef, Option<ModelKey>, Option<Vec<Stand>>);

impl Document {
    /// What model `name` was loaded as, if it has been asked for.
    fn model_key(&self, name: &str) -> Option<&ModelKey> {
        self.models.get(name).map(ModelSlot::key)
    }
}

/// The keys of what each setup is made from now ([`camcraft_session::stage`]),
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
    layouts: HashMap<usize, Option<Key>>,
    /// How many keys have been made: for a test to tell that none was.
    made: usize,
}

/// What the keys [`StageMemo`] keeps were made from: the job, where it is
/// saved, each model's slot (each loaded one kept, so another can never be
/// taken for it by where it was), and each arrangement kept.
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
            memo.layouts.clear();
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
    pub(super) fn keys_shown(&self, index: usize) -> Option<Arc<SetupKeys>> {
        self.keys_now(index, self.shown_machine(index))
    }

    /// How many keys of what setups are made from have been made so far.
    #[cfg(test)]
    pub(super) fn keys_made_so_far(&self) -> usize {
        self.stage_memo().made
    }

    /// What setup `index` is laid out from now ([`stage::layout`]), as
    /// [`Document::keys_now`] keeps its keys.
    fn layout_key(&self, index: usize) -> Option<Key> {
        if let Some(kept) = self.stage_memo().layouts.get(&index) {
            return *kept;
        }
        let made = self.arrangement_for(index).and_then(|arrangement| {
            let models = self.models_given(index);
            stage::layout(
                &self.job,
                index,
                &Models::arranged(models.iter().map(|(n, m)| (*n, &***m)), &arrangement),
            )
        });
        let mut memo = self.stage_memo();
        memo.made += 1;
        memo.layouts.insert(index, made);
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

/// Everything a setup's run was made from. When this differs from what the job
/// holds now, the result is out of date. Its tools and machine are kept
/// without their ids: which library item each is decides nothing cut.
#[derive(Debug, Clone, PartialEq)]
pub struct SetupInputs {
    tolerance: u64,
    setup: Setup,
    tools: BTreeMap<String, ToolSpec>,
    /// The machine it is generated for, by name: none for no machine.
    machine: Option<String>,
    /// That machine as the job has it, where it has it.
    machine_def: Option<Machine>,
    /// That machine's post, where an NC program writes the setup on it: its
    /// checks' notes are held to the smallest step it writes (CC242), though
    /// no path is.
    post: Option<String>,
    stocks: Vec<StockDef>,
    /// Which way its stock's grain runs, where it says: a grain finish lays
    /// its lines along it ([`Job::grain_of`]).
    grain: Option<Grain>,
    models: Vec<ModelSource>,
    /// What each setup it starts from ([`Job::starts`]) is made from, in the
    /// order they run, each for the machine its run is taken for
    /// ([`start_machine`]): its material is what they left, so a change to
    /// any of them puts it out of date ([decision 0079]). Empty for a setup
    /// that starts from fresh blocks.
    ///
    /// [decision 0079]: ../../../../docs/decisions/0079-material-beneath-the-top.md
    starts: Vec<SetupInputs>,
}

impl SetupInputs {
    /// What setup `index` of `job` is made from now, with `doc`'s models,
    /// generated for the machine it is shown for ([`Document::shown_machine`]).
    pub(super) fn of(job: &Job, doc: &Document, index: usize) -> Option<Self> {
        Self::of_for(job, doc, index, doc.shown_machine(index))
    }

    /// What setup `index` of `job` is made from now, with `doc`'s models,
    /// generated for machine `machine`, by name, or for none.
    pub(super) fn of_for(
        job: &Job,
        doc: &Document,
        index: usize,
        machine: Option<&str>,
    ) -> Option<Self> {
        // A start the job refuses (a loop, a name it has not) starts from
        // nothing here: the setup cannot run until it is fixed, and says why.
        let starts = job
            .starts(index)
            .unwrap_or_default()
            .into_iter()
            .map(|earlier| Self::of_for(job, doc, earlier, start_machine(job, earlier, machine)))
            .collect::<Option<Vec<_>>>()?;
        let setup = job.setups.get(index)?.clone();
        let tools = setup
            .operations
            .iter()
            .filter_map(|op| {
                let name = op.tool.as_ref()?;
                Some((name.clone(), job.tools.get(name)?.as_cut()))
            })
            .collect();
        let stocks = setup
            .stocks
            .iter()
            .filter_map(|s| job.stock(s).cloned())
            .collect();
        let models = job
            .models_for(index)
            .into_iter()
            .map(|m| {
                let key = doc.model_key(&m.name).cloned();
                (
                    m.clone(),
                    key,
                    doc.stands_now(&m.name).map(<[Stand]>::to_vec),
                )
            })
            .collect();
        let machine_def = job.machine(machine).map(Machine::without_id);
        let post = post_of(job, index, machine).map(str::to_string);
        let grain = job.grain_of(&setup);
        Some(Self {
            tolerance: job.tolerance.to_bits(),
            setup,
            tools,
            machine: machine.map(str::to_string),
            machine_def,
            post,
            stocks,
            grain,
            models,
            starts,
        })
    }

    /// The paths in these, found from `from`, written from `to`, as a job saved
    /// in another folder has them ([`super::rebase`]).
    pub(super) fn rebase(&mut self, from: &Path, to: &Path) {
        for earlier in &mut self.starts {
            earlier.rebase(from, to);
        }
        if let Some(post) = &mut self.post {
            *post = super::moved_post(post, from, to);
        }
        // A box has no file to find.
        for (m, ..) in self
            .models
            .iter_mut()
            .filter(|(m, ..)| m.box_size.is_none())
        {
            m.path = super::moved(&m.path, from, to);
        }
    }

    /// The part of this that decides where the part and stock sit: not the
    /// operations or their tools.
    fn into_layout(mut self) -> Self {
        self.setup.operations.clear();
        self.tools.clear();
        // Laid out the same whatever machine it is cut on, and whatever the
        // setups it starts from left.
        self.machine = None;
        self.machine_def = None;
        self.post = None;
        self.starts.clear();
        self
    }

    /// Whether these are what setup `index` of `doc`'s job is made from now:
    /// `SetupInputs::of(&doc.job, doc, index) == Some(self)`, found without
    /// copying the setup. The tree asks for every operation every frame.
    pub(super) fn is_now(&self, doc: &Document, index: usize) -> bool {
        let job = &doc.job;
        let Some(setup) = job.setups.get(index) else {
            return false;
        };
        // With the same operations, the tools taken are the ones they name: each
        // must be as it was, or missing as it was.
        self.setup.operations == setup.operations
            && setup
                .operations
                .iter()
                .filter_map(|op| op.tool.as_ref())
                .all(|t| tools_alike(self.tools.get(t), job.tools.get(t)))
            && self.layout_is_now(doc, index)
            && self.material_is_now(doc, index)
            && self.machine_is_now(job)
            && self.post.as_deref() == post_of(job, index, self.machine.as_deref())
            && self.starts_are_now(doc, index)
    }

    /// Whether the setups setup `index` of `doc`'s job starts from are the
    /// ones these started from, each made from what it was then, for the
    /// machine its run is taken for: its material is what they left, so
    /// with any of them changed, no operation of it stands.
    fn starts_are_now(&self, doc: &Document, index: usize) -> bool {
        let job = &doc.job;
        let now = job.starts(index).unwrap_or_default();
        let machine = self.machine.as_deref();
        self.starts.len() == now.len()
            && self.starts.iter().zip(now).all(|(then, earlier)| {
                then.machine.as_deref() == start_machine(job, earlier, machine)
                    && then.is_now(doc, earlier)
            })
    }

    /// Whether these and `other` start from the same setups made from the
    /// same: an operation that clears what the ones before it left plans
    /// over that material, which they shape.
    pub(super) fn starts_alike(&self, other: &Self) -> bool {
        self.starts == other.starts
    }

    /// Whether the machine these were generated for is as `job` has it now.
    /// Only an operation it can change the moves of
    /// ([`machine_shapes`](camcraft_core::run::machine_shapes)) depends on
    /// it, and those after it ([`SetupInputs::op_is_now`]), so a change keeps
    /// the rest; but the checks are held to it, and the times on it, so a run
    /// made before is out of date, and the run made again keeps every path
    /// the machine cannot change and reads them anew, as for another machine
    /// ([decision 0075]).
    ///
    /// [decision 0075]: ../../../../docs/decisions/0075-nc-programs.md
    fn machine_is_now(&self, job: &Job) -> bool {
        self.for_machine(job, self.machine.as_deref())
    }

    /// Whether these were generated for machine `machine`, by name, as `job`
    /// has it now.
    fn for_machine(&self, job: &Job, machine: Option<&str>) -> bool {
        self.machine.as_deref() == machine
            && machines_alike(self.machine_def.as_ref(), job.machine(machine))
    }

    /// Whether what setup `index`'s stocks are made of is as `doc`'s job has
    /// it now. No path depends on it but a grain finish's, and those after
    /// it, on the grain ([`SetupInputs::op_is_now`]), so a change keeps every
    /// other operation; but the chips are held to its window, and the walls
    /// to its grain, so a run made before is out of date, and the run made
    /// again keeps every path it can and the material each left and reads
    /// them anew: the playback block, the colours, the Analyze tab and the
    /// checks all follow ([decision 0061]).
    ///
    /// [decision 0061]: ../../../../docs/decisions/0061-what-the-stock-is-made-of.md
    fn material_is_now(&self, doc: &Document, index: usize) -> bool {
        let job = &doc.job;
        let Some(setup) = job.setups.get(index) else {
            return false;
        };
        let now = setup.stocks.iter().filter_map(|s| job.stock(s));
        self.stocks
            .iter()
            .map(|s| s.material)
            .eq(now.map(|s| s.material))
    }

    /// Whether the part of these that decides where the part and stock sit (see
    /// [`SetupInputs::into_layout`]) is as setup `index` of `doc`'s job has it
    /// now.
    fn layout_is_now(&self, doc: &Document, index: usize) -> bool {
        doc.job
            .setups
            .get(index)
            .is_some_and(|setup| same_but_operations(&self.setup, setup))
            && self.cut_is_now(doc, index)
    }

    /// Whether operation `i` of `setup`, as `job` has it now and generated for
    /// machine `machine`, by name, is as these took it: the operation, its
    /// tool as it was taken then, and, where the machine can change its paths
    /// ([`reaches_paths`] of [`machine_shapes`]), the machine, as `job` has
    /// it now; and where the stock's grain can change them ([`grain_shapes`]:
    /// a grain finish, and those after it), the grain. Where the part and
    /// stock sit is the setup's to ask, once for all its operations.
    /// Generated for another machine, an operation the machine cannot change
    /// is as these took it all the same.
    fn op_is_now(&self, job: &Job, setup: &Setup, i: usize, machine: Option<&str>) -> bool {
        let (Some(then), Some(now)) = (self.setup.operations.get(i), setup.operations.get(i))
        else {
            return false;
        };
        let tool_then = then.tool.as_ref().map(|t| self.tools.get(t));
        let tool_now = now.tool.as_ref().map(|t| job.tools.get(t));
        then == now
            && match (tool_then, tool_now) {
                (Some(a), Some(b)) => tools_alike(a, b),
                (a, b) => a.is_none() && b.is_none(),
            }
            && (!reaches_paths(&setup.operations, i, machine_shapes)
                || self.for_machine(job, machine))
            && (!reaches_paths(&setup.operations, i, grain_shapes)
                || self.grain == job.grain_of(setup))
    }

    /// The first operation of setup `index` of `doc`'s job that would cut
    /// otherwise now than these took it: changed, retooled or removed, or the
    /// machine changed where it can change it; the first of all with what
    /// shapes every cut changed, a setup it starts from changed, or the setup
    /// gone. `None` where every one
    /// would cut the same, one added after them all included.
    pub(super) fn first_changed(&self, doc: &Document, index: usize) -> Option<usize> {
        let Some(setup) = doc.job.setups.get(index) else {
            return Some(0);
        };
        if !self.cut_is_now(doc, index) || !self.starts_are_now(doc, index) {
            return Some(0);
        }
        let machine = self.machine.as_deref();
        (0..self.setup.operations.len()).find(|&i| !self.op_is_now(&doc.job, setup, i, machine))
    }

    /// Whether what shapes the cuts, not what is only posted with them, is as
    /// setup `index` of `doc`'s job has it now ([`Cut`]). A setup renamed, or
    /// given another work offset or post, still cuts the same paths.
    fn cut_is_now(&self, doc: &Document, index: usize) -> bool {
        Cut::now(doc, index).is_some_and(|now| now == self.cut())
    }

    /// Whether these and `other` shape the cuts alike ([`Cut`]).
    pub(super) fn cuts_alike(&self, other: &Self) -> bool {
        self.cut() == other.cut()
    }

    /// Whether operation `i`'s passes, worked out from these, are as they
    /// would be worked out from `other` for what of the machine can change
    /// them: either the machine cannot ([`reaches_passes`] of
    /// [`machine_shapes`]), or both are for the same machine, alike.
    pub(super) fn passes_alike_on_machines(&self, other: &Self, i: usize) -> bool {
        !reaches_passes(&other.setup.operations, i, machine_shapes)
            || (self.machine == other.machine
                && machines_alike(self.machine_def.as_ref(), other.machine_def.as_ref()))
    }

    /// Whether operation `i`'s passes, worked out from these, are as they
    /// would be worked out from `other` for the stock's grain: either the
    /// grain cannot change them ([`reaches_passes`] of [`grain_shapes`]), or
    /// both have it running the same way.
    pub(super) fn passes_alike_on_grain(&self, other: &Self, i: usize) -> bool {
        !reaches_passes(&other.setup.operations, i, grain_shapes) || self.grain == other.grain
    }

    /// What of these shapes the cuts.
    fn cut(&self) -> Cut<'_> {
        Cut {
            tolerance: self.tolerance,
            setup: (
                &self.setup.models,
                &self.setup.stocks,
                &self.setup.orientation,
                &self.setup.origin,
            ),
            fixtures: &self.setup.fixtures,
            stocks: self.stocks.iter().map(shape).collect(),
            models: self
                .models
                .iter()
                .map(|(m, key, stands)| (m, key.as_ref(), stands.as_deref()))
                .collect(),
        }
    }

    /// How many operations the setup had.
    pub(super) fn operations(&self) -> usize {
        self.setup.operations.len()
    }

    /// Operation `i` as these took it, with its tool as it was then.
    pub(super) fn operation(&self, i: usize) -> Option<(&Operation, Option<&ToolSpec>)> {
        let op = self.setup.operations.get(i)?;
        Some((op, op.tool.as_ref().and_then(|t| self.tools.get(t))))
    }
}

/// What shapes a setup's cuts, as against what is only posted with them: the
/// tolerance; which models and stocks it has, how the part sits and where its
/// work zero is; its fixtures, which every operation keeps clear of; and the
/// stocks' names and shapes and the models themselves, each model as loaded
/// and where its copies stand. Every operation's passes are worked out from
/// these. What a stock is made of shapes none of them, only what is read of
/// them ([`SetupInputs::material_is_now`]); the machine shapes only the
/// operations it can change, and those after them
/// ([`SetupInputs::op_is_now`]).
#[derive(PartialEq)]
struct Cut<'a> {
    tolerance: u64,
    setup: (&'a [String], &'a [String], &'a Orientation, &'a Origin),
    fixtures: &'a [FixtureDef],
    stocks: Vec<(&'a str, &'a StockSpec)>,
    models: Vec<ModelCut<'a>>,
}

/// A model as it shapes the cuts: as defined, as loaded, and where its copies
/// stand ([`ModelSource`], borrowed).
type ModelCut<'a> = (&'a ModelDef, Option<&'a ModelKey>, Option<&'a [Stand]>);

impl<'a> Cut<'a> {
    /// What shapes setup `index` of `doc`'s job's cuts now: `None` for a
    /// setup there is not.
    fn now(doc: &'a Document, index: usize) -> Option<Self> {
        let job = &doc.job;
        let setup = job.setups.get(index)?;
        Some(Self {
            tolerance: job.tolerance.to_bits(),
            setup: (
                &setup.models,
                &setup.stocks,
                &setup.orientation,
                &setup.origin,
            ),
            fixtures: &setup.fixtures,
            stocks: setup
                .stocks
                .iter()
                .filter_map(|s| job.stock(s))
                .map(shape)
                .collect(),
            models: job
                .models_for(index)
                .into_iter()
                .map(|m| (m, doc.model_key(&m.name), doc.stands_now(&m.name)))
                .collect(),
        })
    }
}

/// An operation as a run made it, and the material after it in that run.
type KeptOp<'a> = (&'a OperationResult, Option<&'a Arc<PackedStock>>);

/// Operation `i` as `ran` made it, where a run can keep it: it has paths;
/// with the material after it.
fn made_of(ran: &RanSetup, i: usize) -> Option<KeptOp<'_>> {
    let result = &ran.ran.result;
    let op = result.operations.get(i).filter(|op| op.made.has_paths())?;
    Some((op, result.keyframes.get(i + 1)))
}

/// Whether machines `a` and `b` cut alike, both there or both not: the same
/// but for which library machine each is and its post ([`Machine::as_cut`]),
/// which decide nothing cut, so a job linked to its library is as it was
/// generated, and a machine given another post keeps every path. The post
/// is held apart ([`SetupInputs::post`]).
fn machines_alike(a: Option<&Machine>, b: Option<&Machine>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.as_cut() == b.as_cut(),
        (a, b) => a.is_none() && b.is_none(),
    }
}

/// Whether tools `a` and `b` cut alike, both there or both not: the same but
/// for which library tool each is, its coating and what each preset is for
/// ([`ToolSpec::cuts_as`]), which decide nothing cut, so a job linked to its
/// library is as it was generated. A run keeps its tools without them
/// ([`ToolSpec::as_cut`]), so the job's own are read without them too.
pub(super) fn tools_alike(a: Option<&ToolSpec>, b: Option<&ToolSpec>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.cuts_as(b),
        (a, b) => a.is_none() && b.is_none(),
    }
}

/// The post of machine `machine`, where an NC program writes setup `index` of
/// `job` on it.
fn post_of<'a>(job: &'a Job, index: usize, machine: Option<&str>) -> Option<&'a str> {
    let setup = job.setups.get(index)?;
    let output = job
        .outputs_of(&setup.name)
        .find(|o| Some(o.machine.as_str()) == machine)?;
    job.post_of(output).ok()
}

/// A stock as it shapes the cuts: its name and its shape.
fn shape(s: &StockDef) -> (&str, &StockSpec) {
    (&s.name, &s.spec)
}

/// What a setup's part's shadow in its turned frame is cast from: how the part
/// sits, and each of its models in the setup's order, as loaded (its file,
/// units, tolerance and placement, [`ModelKey`]), or `None` for one not
/// loaded, and where its copies stand. Two layouts with the same cast the same
/// shadow there, whatever their stock or work zero, which only moves it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShadowKey {
    orientation: Orientation,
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

/// Whether two setups are the same but for their operations. Every field is named,
/// so one added to `Setup` has to be decided on here.
fn same_but_operations(a: &Setup, b: &Setup) -> bool {
    let Setup {
        name,
        models,
        stocks,
        starts_from,
        orientation,
        origin,
        // What they come to is in the origin, compared.
        expressions: _,
        // Laid out with the part, and every operation keeps clear of them.
        fixtures,
        operations: _,
    } = a;
    *name == b.name
        && *models == b.models
        && *stocks == b.stocks
        && *starts_from == b.starts_from
        && *orientation == b.orientation
        && *origin == b.origin
        && *fixtures == b.fixtures
}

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
    /// Made, but it, its tool or its setup's layout has changed since.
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
    /// the one its dot shows ([`Document::worst_status`]).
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
    /// The machine setup `index` is shown as generated for, by name: the
    /// selected NC program's, where it writes the setup, else the first NC
    /// program's that writes it ([`Job::first_machine`]).
    pub fn shown_machine(&self, index: usize) -> Option<&str> {
        let setup = self.job.setups.get(index)?;
        if let Selection::Output(name) = &self.selection
            && let Some(o) = self.job.output(name)
            && o.includes(&setup.name)
        {
            return Some(&o.machine);
        }
        self.job.first_machine(index)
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
        let state = self.setups.entry(name.to_string()).or_default();
        state.show_machine(machine.as_deref());
        state
    }

    /// The models setup `index` needs, if every one is loaded.
    pub fn models_for_run(&self, index: usize) -> Option<BTreeMap<String, Arc<Model>>> {
        self.job
            .models_for(index)
            .iter()
            .map(|m| {
                let model = self.models.get(&m.name)?.model()?;
                Some((m.name.clone(), model.clone()))
            })
            .collect()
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
        let kept = only.map(|_| self.kept(setup, machine)).unwrap_or_default();
        let runs = |i: usize| match only {
            Some(k) => i == k || kept.get(i).is_some_and(Option::is_some),
            None => true,
        };
        if let Err(e) = check_runnable(&self.job, index, machine, &runs) {
            return Some(e.to_string());
        }
        let dir = self.dir();
        for m in self.job.models_for(index) {
            match self.models.get(&m.name) {
                Some(ModelSlot::Ready(k, ..))
                    if *k != ModelKey::of(&dir, m, self.job.tolerance) =>
                {
                    return Some(format!("'{}' is being placed", m.name));
                }
                Some(ModelSlot::Ready(..)) => {}
                Some(ModelSlot::Loading(_)) => return Some(format!("'{}' is loading", m.name)),
                Some(ModelSlot::Failed { why, .. }) => return Some(why.clone()),
                None => return Some(format!("'{}' is not loaded", m.name)),
            }
        }
        // Nothing is cut where it may yet stand otherwise.
        self.sheets_hold_back(index)
    }

    /// What a run of setup `index` does with each operation: keeps every one
    /// made before and unchanged since, up to the first that is not, with the
    /// material it left; and makes that one and every one after it again,
    /// since each cuts what the ones before it left: linking again the passes
    /// kept for one unchanged itself ([`PassCache`]), and working out the
    /// rest. Or, for operation `only`, makes it alone, keeps the others it
    /// can, and leaves out the rest.
    ///
    /// [`PassCache`]: super::passes::PassCache
    #[cfg(test)]
    pub fn plans(&self, index: usize, only: Option<usize>) -> Vec<Plan> {
        self.plans_for(index, self.shown_machine(index), only)
    }

    /// As [`Document::plans`], for a run for machine `machine`. A setup
    /// generated for more than one machine keeps, and links again, what its
    /// runs for the others made of the operations that machine cannot change
    /// ([`Document::standing`]): each is worked out once for them all, and
    /// only what is read of it is read for each.
    pub fn plans_for(&self, index: usize, machine: Option<&str>, only: Option<usize>) -> Vec<Plan> {
        let Some(setup) = self.job.setups.get(index) else {
            return Vec::new();
        };
        let kept = self.kept(setup, machine);
        let standing = self.standing(setup, machine);
        let keep = |(op, after): KeptOp<'_>, use_after: bool| {
            Plan::Keep(Box::new(Kept {
                result: op.clone(),
                after: after.filter(|_| use_after).cloned(),
            }))
        };
        // Its passes, linked again where they are kept for it as it is now:
        // from its runs for this machine, or for another where the machine
        // cannot change them ([`SetupInputs::passes_alike_on_machines`]).
        let now = SetupInputs::of_for(&self.job, self, index, machine);
        let state = self.setups.get(&setup.name);
        let make = |i: usize| {
            let (now, state) = (now.as_ref()?, state?);
            let found = std::iter::once(machine.map(str::to_string))
                .chain(
                    state
                        .machines()
                        .into_iter()
                        .filter(|m| m.as_deref() != machine),
                )
                .find_map(|m| state.run_for(m.as_deref()).passes?.find(now, i))?;
            Some(Plan::Relink(found))
        };
        (0..setup.operations.len())
            .map(|i| match (only, kept.get(i).copied().flatten()) {
                (Some(k), _) if i == k => make(i).unwrap_or(Plan::Generate),
                // Kept where what is before it is not: cut again, into it.
                (Some(_), Some(op)) => keep(op, false),
                (Some(_), None) => Plan::Skip,
                (None, _) if i < standing.len() => {
                    standing.get(i).map_or(Plan::Generate, |&op| keep(op, true))
                }
                (None, _) => make(i).unwrap_or(Plan::Generate),
            })
            .collect()
    }

    /// What `setup` last made of each of its operations for machine
    /// `machine`, where a run of another operation alone can keep it: it has
    /// paths, and nothing it was made from has changed; with the material
    /// after it. Empty when it has not run.
    fn kept(&self, setup: &Setup, machine: Option<&str>) -> Vec<Option<KeptOp<'_>>> {
        let Some(ran) = self
            .setups
            .get(&setup.name)
            .and_then(|s| s.run_for(machine).ran)
        else {
            return Vec::new();
        };
        let unchanged = self.unchanged(&setup.name, machine);
        unchanged
            .iter()
            .enumerate()
            .map(|(i, &same)| made_of(ran, i).filter(|_| same))
            .collect()
    }

    /// The operations a whole run of `setup` for machine `machine` keeps,
    /// from the first, each with the material after it: of each of its runs,
    /// its own first and then those for its other machines, the operations
    /// unchanged since, from the first up to one that is not; of a run for
    /// another machine only those the machine cannot change
    /// ([`SetupInputs::op_is_now`]). Each cuts what the ones before it left,
    /// and those are the same in every run that keeps them, so an operation
    /// may be kept from one run and the next from another.
    fn standing(&self, setup: &Setup, machine: Option<&str>) -> Vec<KeptOp<'_>> {
        let (Some(state), Some(index)) =
            (self.setups.get(&setup.name), self.setup_index(&setup.name))
        else {
            return Vec::new();
        };
        let runs: Vec<(&RanSetup, usize)> = std::iter::once(machine.map(str::to_string))
            .chain(
                state
                    .machines()
                    .into_iter()
                    .filter(|m| m.as_deref() != machine),
            )
            .filter_map(|m| {
                let ran = state.run_for(m.as_deref()).ran?;
                let unchanged = self.unchanged_from(&ran.inputs, index, machine);
                let standing = (0..setup.operations.len())
                    .take_while(|&i| unchanged.get(i) == Some(&true) && made_of(ran, i).is_some())
                    .count();
                Some((ran, standing))
            })
            .collect();
        (0..setup.operations.len())
            .map_while(|i| {
                runs.iter()
                    .filter(|(_, standing)| i < *standing)
                    .find_map(|(ran, _)| made_of(ran, i))
            })
            .collect()
    }

    /// Whether each operation of setup `name` is as it was when the setup last
    /// ran for machine `machine` ([`Document::unchanged_from`]). Empty when it
    /// has not run.
    fn unchanged(&self, name: &str, machine: Option<&str>) -> Vec<bool> {
        let then = self
            .setups
            .get(name)
            .and_then(|s| s.run_for(machine).ran)
            .map(|r| &r.inputs);
        match (then, self.setup_index(name)) {
            (Some(then), Some(index)) => self.unchanged_from(then, index, machine),
            _ => Vec::new(),
        }
    }

    /// Whether each operation of setup `index` is as `then` took it,
    /// generated for machine `machine`: the operation, its tool, the machine
    /// where it can change it, and where the part and stock sit and the
    /// setups it starts from, which are found once for them all.
    fn unchanged_from(&self, then: &SetupInputs, index: usize, machine: Option<&str>) -> Vec<bool> {
        let Some(setup) = self.job.setups.get(index) else {
            return Vec::new();
        };
        let laid_out = then.layout_is_now(self, index) && then.starts_are_now(self, index);
        (0..setup.operations.len())
            .map(|i| laid_out && then.op_is_now(&self.job, setup, i, machine))
            .collect()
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
    /// setup leaves now ([`SetupInputs::is_now`]).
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
                // What shapes every cut (see [`SetupInputs::cut_is_now`]), then
                // each operation and its tool.
                let then = &ran.inputs;
                let cut = then.cut_is_now(self, index);
                let m = machine.as_deref();
                if let Some(first) =
                    (0..len).find(|&i| !(cut && then.op_is_now(&self.job, setup, i, m)))
                {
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
        let Some(inputs) = self
            .setup_index(name)
            .and_then(|i| SetupInputs::of_for(&job, self, i, machine))
        else {
            return seq;
        };
        let count = inputs.setup.operations.len();
        let kept = (0..count)
            .map(|i| matches!(plans.get(i), Some(Plan::Keep(_))))
            .collect();
        let running = Running {
            seq,
            job,
            inputs,
            control,
            stage: (Stage::Preparing, Instant::now()),
            ops: vec![None; count],
            kept,
            made: 0,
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
        self.on_run(seq, |state, shown| {
            let Some(running) = state.running.as_mut() else {
                return;
            };
            running.made = ran.result.operations.len();
            // What is made is drawn as made: its preview goes.
            running.preview_again();
            let (inputs, job) = (running.inputs.clone(), running.job.clone());
            let made = RanSetup {
                inputs,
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

    /// How far setup `name`'s run in flight has got with its operations
    /// together, from 0 to 1: each operation it makes an equal share, one
    /// made or kept all of its own, one under way as far as it has got.
    /// `None` until it has started on one.
    pub fn generated_share(&self, name: &str) -> Option<f64> {
        let machine = self.shown_machine_of(name);
        let running = self.setups.get(name)?.run_for(machine.as_deref()).running?;
        let ops = &running.inputs.setup.operations;
        let kept = |i: usize| running.kept.get(i).copied().unwrap_or(false);
        let started = running.made > 0
            || running.ops.iter().any(Option::is_some)
            || running.kept.iter().any(|k| *k);
        let making: Vec<usize> = (0..ops.len())
            .filter(|&i| ops.get(i).is_some_and(|o| o.enabled))
            .collect();
        if !started || making.is_empty() {
            return None;
        }
        let each = share(1, making.len());
        let done: f64 = making
            .iter()
            .map(|&i| {
                if i < running.made || kept(i) {
                    1.0
                } else {
                    running.control.done(i)
                }
            })
            .sum();
        Some((done * each).clamp(0.0, 1.0))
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
            .and_then(|((inputs, halt), i)| match halt {
                Halt::Failed { at, .. } if inputs.is_now(self, i) => Some(*at),
                _ => None,
            });
        let status = |(index, op): (usize, &Operation)| {
            if !op.enabled {
                return OpStatus::Disabled;
            }
            // In flight: what it has made is as it stands, below; what it keeps
            // stands as it was; the rest is under way or waiting its turn.
            if let Some(r) = running
                && index >= r.made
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
            match ran.and_then(|r| r.ran.result.operations.get(index)) {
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
    /// toolpaths laid out for drawing ([`Scene::build`]) where it ran; or it
    /// was stopped, and what it made so far stands; or it failed, and the
    /// setup is left as it is until it changes. A reply for a run since
    /// superseded, or for a setup since removed, is dropped; one for a setup
    /// renamed since goes to it by its new name.
    pub fn finished(&mut self, seq: u64, result: Result<(Ran, Scene), SessionError>) {
        let Some((setup, machine)) = self.running_as(seq) else {
            return;
        };
        let who = self.who(&setup, machine.as_deref());
        let mut log: Vec<(Level, String)> = Vec::new();
        self.on_run(seq, |state, shown| {
            let Some(running) = state.running.take() else {
                return;
            };
            match result {
                Ok((ran, scene)) => {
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
                            format!("{who} did NOT pass its checks: it would be refused"),
                        )
                    });
                    let made = RanSetup {
                        inputs: running.inputs,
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
                        running.inputs,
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
                    running.inputs,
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
            let Some(inputs) = SetupInputs::of_for(&self.job, self, index, machine.as_deref())
            else {
                continue;
            };
            self.state_mut(name)
                .with_machine(machine.as_deref(), |state| {
                    if let Some(running) = &state.running {
                        running.control.stop();
                    }
                    state.halted = Some((inputs, Halt::Stopped));
                });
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
                if let Some(first) = running.inputs.first_changed(self, index) {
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
            if !setup.operations.iter().any(|o| o.enabled) {
                continue;
            }
            let shares = self.shares_runs(index);
            let mut one = false;
            for machine in self.machines_in_turn(index) {
                let run = self.setups.get(&setup.name).map(|s| s.run_for(machine));
                let busy = run.is_some_and(|r| r.running.is_some());
                let held = run
                    .and_then(|r| r.halted)
                    .is_some_and(|(inputs, _)| inputs.is_now(self, index));
                if !busy
                    && !held
                    && matches!(
                        self.status_for(&setup.name, machine),
                        Status::NotRun | Status::Stale
                    )
                    && !(shares && one)
                    && !self.waits(&setup.name, machine)
                    && self
                        .cannot_generate_for(&setup.name, machine, None)
                        .is_none()
                {
                    out.push((setup.name.clone(), machine.map(str::to_string)));
                    one = true;
                }
            }
        }
        out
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
    /// generated for asks most to be looked at: what its dot in the tree
    /// shows. Running while any run of it is.
    pub fn worst_status(&self, name: &str) -> Status {
        let Some(index) = self.setup_index(name) else {
            return Status::NotRun;
        };
        self.job
            .machines_of(index)
            .into_iter()
            .map(|m| self.status_for(name, m))
            .min_by_key(|s| s.rank())
            .unwrap_or(Status::NotRun)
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
        if let Some((inputs, halt)) = run.halted
            && index.is_some_and(|i| inputs.is_now(self, i))
        {
            return match halt {
                Halt::Stopped => Status::Stopped,
                Halt::Failed { .. } => Status::Failed,
            };
        }
        let Some(ran) = run.ran else {
            return Status::NotRun;
        };
        let now = index.is_some_and(|i| ran.inputs.is_now(self, i));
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
        } else if ran.ran.warnings.is_empty() {
            Status::Verified
        } else {
            Status::Warnings
        }
    }

    /// Lay out setup `name` for drawing, if anything it depends on has changed.
    ///
    /// Returns how far everything drawn moved when only the work zero did: the
    /// setup is drawn measured from it, so a view kept on the part moves with it.
    pub fn refresh_layout(&mut self, name: &str) -> Option<DVec3> {
        let index = self.setup_index(name)?;
        let grain = self.grain_of(index);
        // Asked every frame, so compared in place and copied only when changed.
        if let Some(layout) = self.layout_now(index) {
            // What the stock is made of moves nothing: only the grain drawn on
            // it, where that is what changed.
            if layout.grain != grain {
                self.regrain(name, grain);
            }
            return None;
        }
        // While a sheet of it is being arranged, where its parts will stand is
        // not known: the layout drawn stays until it is.
        if !self.sheets_laid(index) {
            return None;
        }
        let inputs = SetupInputs::of(&self.job, self, index)?.into_layout();
        let inputs = (inputs, self.ready_models().cloned().collect());
        let meshes = self.bodies();
        let prepared = match prepare(&self.job, index, &meshes) {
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
                prepare(&job, index, &meshes).map(|p| (p, false))
            }
            other => other.map(|p| (p, true)),
        };
        let outline = prepared
            .as_ref()
            .map(|(p, found)| outline(p, *found, grain))
            .unwrap_or_default();
        // Laid out as the job has it, its work zero found: what a run may take.
        let exact = matches!(prepared, Ok((_, true)));
        let prepared = prepared
            .map(|(p, _)| Arc::new(p))
            .map_err(|e| e.to_string());
        let shadow_key = self.shadow_key(index)?;
        // The same models turned the same way cast the same shadow: a stock or
        // a work zero changed only moves it.
        if let (Ok(p), Some(kept)) = (&prepared, self.kept_shadow(&shadow_key)) {
            p.adopt_shadow(&kept);
        }
        let state = self.setups.entry(name.to_string()).or_default();
        let before = state
            .layout
            .as_ref()
            .and_then(|l| l.prepared.as_ref().ok())
            .map(|p| p.frame);
        let after = prepared.as_ref().ok().map(|p| p.frame);
        state.layout = Some(Layout {
            inputs,
            exact,
            prepared,
            shadow_failed: None,
            shadow_key,
            outline,
            grain,
            outline_key: next_key(),
            key: next_key(),
        });
        match (before, after) {
            (Some(b), Some(a)) if b.orientation == a.orientation && b.origin != a.origin => {
                Some(b.origin - a.origin)
            }
            _ => None,
        }
    }

    /// Each layout whose part's shadow should be cast, off the window's
    /// thread, and is not: by its key, with the setup laid out, to cast it on.
    /// What the view and the panel draw from the shadow (a silhouette
    /// boundary, what a tool cuts outside the part) waits for it rather than
    /// casting it while a frame is drawn, which for a large part takes a
    /// while. A setup with one being cast waits for it to finish before it
    /// asks for another.
    pub fn shadows_wanted(&self) -> Vec<(u64, Arc<Prepared>)> {
        self.setups
            .values()
            .filter(|s| s.casting.is_none())
            .filter_map(|s| {
                let layout = s.layout.as_ref()?;
                let prepared = layout.prepared.as_ref().ok()?;
                let wanted = prepared.cast_shadow().is_none() && layout.shadow_failed.is_none();
                wanted.then(|| (layout.key, prepared.clone()))
            })
            .collect()
    }

    /// A worker has started casting the shadow of the layout keyed `key`.
    pub fn casting(&mut self, key: u64) {
        if let Some(state) = self
            .setups
            .values_mut()
            .find(|s| s.layout.as_ref().is_some_and(|l| l.key == key))
            && let Some(layout) = &state.layout
        {
            state.casting = Some((key, layout.shadow_key.clone()));
        }
    }

    /// The shadow of the layout keyed `key` has been cast, and is `result`,
    /// in its setup's turned frame, or could not be, and why. Kept for any
    /// layout or run of the same models turned the same way; the setup's layout
    /// now, made again since it was asked for, takes it if it is one of those.
    /// Its setup may ask for another.
    pub fn cast(&mut self, key: u64, result: Result<Arc<Shadow>, String>) {
        let Some(state) = self
            .setups
            .values_mut()
            .find(|s| s.casting.as_ref().is_some_and(|(k, _)| *k == key))
        else {
            return;
        };
        let Some((_, shadow_key)) = state.casting.take() else {
            return;
        };
        match result {
            Ok(turned) => {
                if let Some(layout) = &state.layout
                    && layout.shadow_key == shadow_key
                    && let Ok(p) = &layout.prepared
                {
                    p.adopt_shadow(&turned);
                }
                self.turned_shadows.retain(|(k, _)| *k != shadow_key);
                self.turned_shadows.push((shadow_key, turned));
                if self.turned_shadows.len() > KEPT_SHADOWS {
                    self.turned_shadows.remove(0);
                }
            }
            Err(why) => {
                if let Some(layout) = state.layout.as_mut()
                    && layout.key == key
                {
                    layout.shadow_failed = Some(why);
                }
            }
        }
    }

    /// What setup `index`'s part's shadow would be cast from now.
    fn shadow_key(&self, index: usize) -> Option<ShadowKey> {
        let setup = self.job.setups.get(index)?;
        Some(ShadowKey {
            orientation: setup.orientation,
            models: self
                .job
                .models_for(index)
                .iter()
                .map(|m| {
                    let stands = self.stands_now(&m.name).map(<[Stand]>::to_vec);
                    (self.model_key(&m.name).cloned(), stands)
                })
                .collect(),
        })
    }

    /// The shadow kept for `key`, if one is.
    fn kept_shadow(&self, key: &ShadowKey) -> Option<Arc<Shadow>> {
        self.turned_shadows
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, s)| Arc::clone(s))
    }

    /// The names of the models loaded: one that finishes loading changes the
    /// layout without changing the job.
    fn ready_models(&self) -> impl Iterator<Item = &String> {
        self.models
            .iter()
            .filter(|(_, s)| s.model().is_some())
            .map(|(n, _)| n)
    }

    /// Which way setup `index`'s stock's grain runs in its level, where the
    /// stock says and the setup looks down on it, as a run reads it.
    fn grain_of(&self, index: usize) -> Option<DVec2> {
        let setup = self.job.setups.get(index)?;
        let frame = Frame {
            orientation: setup.orientation,
            origin: DVec3::ZERO,
        };
        frame.level(self.job.grain_of(setup)?.direction())
    }

    /// Setup `name`'s layout drawn again with its grain along `grain`, all
    /// else as it was laid out.
    fn regrain(&mut self, name: &str, grain: Option<DVec2>) {
        let Some(layout) = self.setups.get_mut(name).and_then(|s| s.layout.as_mut()) else {
            return;
        };
        if let Ok(p) = &layout.prepared {
            layout.outline = outline(p, layout.exact, grain);
            layout.outline_key = next_key();
        }
        layout.grain = grain;
    }

    /// Setup `index`'s layout, if it is laid out as it would be now.
    fn layout_now(&self, index: usize) -> Option<&Layout> {
        let setup = self.job.setups.get(index)?;
        self.setups.get(&setup.name)?.layout.as_ref().filter(|l| {
            l.inputs.0.layout_is_now(self, index) && l.inputs.1.iter().eq(self.ready_models())
        })
    }

    /// What a run of setup `index` can take of it laid out already: the setup
    /// as laid out, with whatever has been worked out from its part, where it
    /// is laid out as the job has it now; or else its part's shadow, kept
    /// from a layout of the same models turned the same way.
    pub fn laid_out_for_run(&self, index: usize) -> LaidOut {
        let laid_out = self
            .layout_now(index)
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

/// What a setup waits for, said under its operations: setup `on`, which it
/// starts from, standing at `status` ([`Document::waits_for_start`]).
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

/// The stock's edges, its grain on its underside where `grain` says which way it
/// runs in the setup's level, each fixture's clearance round it at its top
/// ([`crate::view::fixtures::clearance_lines`]), and the work zero's axes,
/// sized to the part:
/// not the axes where the work zero was not `found`, and the part is drawn
/// from the model's own zero instead.
fn outline(p: &Prepared, found: bool, grain: Option<DVec2>) -> Vec<Outline> {
    let edges = p.stocks.iter().flat_map(box_edges).map(|(a, b)| Outline {
        a,
        b,
        kind: OutlineKind::Stock,
    });
    let grained = grain.into_iter().flat_map(|g| {
        p.stocks
            .iter()
            .flat_map(move |s| grain_lines(s, g))
            .map(|(a, b)| Outline {
                a,
                b,
                kind: OutlineKind::Grain,
            })
    });
    let clear = crate::view::fixtures::clearance_lines(&p.fixtures)
        .into_iter()
        .map(|(a, b)| Outline {
            a,
            b,
            kind: OutlineKind::Fixture,
        });
    let mut out: Vec<Outline> = edges.chain(grained).chain(clear).collect();
    if !found {
        return out;
    }
    let size = p.stock_bounds().extent().length();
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod then_and_now;
