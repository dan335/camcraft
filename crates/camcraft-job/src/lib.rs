//! The job model: models, layouts and setups, each setup an ordered list of
//! operations sharing its layout's blocks.
//!
//! This is the contract between a person and the engine. A job keeps three
//! groups ([decision 0091]):
//!
//! - **Models**: the shapes it machines, each a design file referenced by path
//!   relative to the job file, never copied in, or a box. A model stands
//!   nowhere by itself.
//! - **Layouts** ([`Layout`]): blocks of material and the parts laid out in
//!   them, each part a model and where it stands, in the layout's own
//!   coordinates. A block is a physical thing, so a top and a bottom setup
//!   hold one layout and each sees it from its side.
//! - **Setups**: the layouts each holds on the machine, which way up and where
//!   ([`LayoutPlace`]), where its work zero is, which of the parts it
//!   machines, and its operations.
//!
//! [decision 0091]: ../../../docs/decisions/0091-layouts.md
//!
//! And its **machines** ([`JobMachine`]), each with its **programs**
//! ([`Program`]): what the machine is, its post among it, and one program for each
//! setup cut on it, with the work offset it is cut at there and where its files
//! go. A setup can be cut on any machine; what it makes is of the setup and a
//! machine.
//!
//! An operation has four parts, **Geometry, Heights, Passes, Linking**, a
//! factoring that maps one-to-one onto the provisions this project was built
//! around, so the parameter layer never needs restructuring as strategies are
//! added. Geometry is four settings, since it means different things to
//! different strategies: the picks (`selection`), a 3D machining `boundary`, a
//! 2D `outline`, and the `surfaces` a 3D operation machines and avoids.
//!
//! # Heights are symbolic
//!
//! `clearance = { ref = "stock-top", offset = 10 }` rather than a bare number. A job
//! written against one block of material then works against a taller one, and the
//! meaning survives being read six months later. Absolute numbers are still
//! available, but they have to be asked for.
//!
//! # One stock per setup, threaded
//!
//! A setup's operations run in order against a single block. Each reads the
//! material as it currently stands and writes back what it removed, so a finishing
//! pass never re-cuts what roughing already cleared. Rest machining is not a
//! feature here; it is the consequence of that ordering.
//!
//! A setup starts from fresh blocks of its layout, or, where it says so
//! ([`Setup::starts_from`]), from what another setup of the job left of the
//! same layout: a bottom setup from what the top one cut. The setup it names
//! runs first, wherever it is listed ([`Job::run_order`]), and may itself start
//! from another. Its run starts from its own fresh blocks less what every
//! setup it starts from ([`Job::starts`]) removed, each as it ran
//! (`run_prepared_from`, decision 0079); a
//! run not given what they left refuses it rather than cut it from fresh
//! blocks.
//!
//! A setup may list its **fixtures** ([`FixtureDef`]): the clamps, screws,
//! fences, vises and jigs standing on the table while it is cut, neither part
//! nor material, each a box, a cylinder or one of the job's models, placed in
//! the setup's frame as it stands on the machine. They are read, checked and
//! placed, and every move is kept clear of them (`camcraft_toolpath::fixtures`,
//! decision 0080).
//!
//! # Picked features
//!
//! A work zero can sit on a point picked on a model, and an operation can be kept
//! to faces or edges picked on one ([`FeatureRef`], [`PointRef`]). A pick is saved
//! as the model's name, the feature's number, and a point on it in model
//! coordinates. The point is what the pick *is*: the number is only a quick way to
//! find it while the model is unchanged. A model tessellated again, or re-exported
//! with its faces in another order, still has a face through that point, so the
//! pick survives; a model edited so the point is on nothing any more says so, and
//! nothing is cut until the pick is made again. See `camcraft_engine::setup::features`.
//!
//! # Format
//!
//! A job file says its format, [`JOB_VERSION`] for this build's, and what a file
//! of a format means never changes: what it says and, for every setting it
//! leaves out, the default that format gives it. So the defaults are part of the
//! format. This format's are recorded in `crates/camcraft-job/job-defaults/`,
//! and a test (`defaults`) fails when the code's differ from the record: a
//! default changed, a key renamed, or a setting added whose default cuts
//! otherwise than files did without it, is a new format. A file of an older
//! format is read as this one a step at a time ([`migrate`]), and a file of a
//! newer one is refused, naming both.
//!
//! A saved job says which camcraft wrote it ([`WrittenBy`]): for the person
//! reading the file, never read for meaning.

/// A number's default in a job file, and the test that leaves it out of the
/// file when it is that default: `default_fn()` and `is_default_fn(&v)`, for
/// serde's `default` and `skip_serializing_if`. Compared exactly, as a value
/// read back is the value written.
macro_rules! default_number {
    ($(#[$doc:meta])* $vis:vis $default:ident, $is_default:ident = $value:expr) => {
        $(#[$doc])*
        $vis fn $default() -> f64 {
            $value
        }

        // Serde's `skip_serializing_if` hands the field by reference.
        #[allow(clippy::trivially_copy_pass_by_ref)]
        fn $is_default(v: &f64) -> bool {
            v.to_bits() == $default().to_bits()
        }
    };
}

default_number!(
    /// A quarter turn, in degrees.
    ninety, is_ninety = 90.0
);

pub mod chip_window;
pub mod drill;
pub mod entries;
mod error;
pub mod expr;
mod expressions;
pub mod face_up;
mod fixture;
mod geometry;
mod heights;
mod layout;
pub mod limits;
mod linking;
mod locate;
mod machine;
mod material;
pub mod metal;
pub mod migrate;
mod model;
pub mod must;
mod operation;
pub mod orientation;
mod passes;
mod pick;
mod program;
pub mod quantity;
mod resolve;
pub mod say;
pub mod settings;
mod setup;
mod split;
mod stages;
pub mod stand;
pub mod starting;
mod starts;
mod strategy_spec;
pub mod testing;
mod tool;
mod tool_numbers;
pub mod tool_shape;
mod unread;
mod uses;
mod validate;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod defaults;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests_fixtures;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests_layouts;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests_locate;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests_metal;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests_model_turn;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests_sheets;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests_starts;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests_surfaces;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

pub use error::JobError;
pub use expressions::{
    ExpressionFault, ExpressionOf, Keeps, NAMES as EXPRESSION_NAMES, Reading, Rewrite, Trial,
    UnitChange, Unkept, Variable, VariableValues, Worked, formula_setting, variable_name_fault,
};
pub use fixture::{FIXTURE_CLEARANCE, FixtureDef, FixturePlace, FixtureShape};
pub use geometry::{
    Boundary, Containment, MachiningBoundary, ModelSurfaces, Outline, Selection, SurfaceAction,
    SurfaceGroup, Surfaces,
};
pub use heights::{Height, HeightContext, HeightRef, Heights, Picks};
pub use layout::{Layout, LayoutPart, LayoutPlace, Repeat, TabShape, Tabs};
pub use linking::{Entry, LeadSizes, Leads, Linking, Retraction, SLOT_RAMP_STEPDOWN};
pub use locate::{
    FIT, INTO_SPOILBOARD, Locate, PIN_SIZES, PinRole, PinSize, Pins, TurnAbout, cannot_bore,
    turn_about,
};
pub use machine::{DEFAULT_POST, Machine, MachineFault, Motion, MotionFault, SpindleFault, torque};
pub use material::{Family, Grade, Grain, GrainAxis, Material, MaterialKind, Species, named};
pub use model::{
    Arranged, FixedBox, LengthUnit, MOST_COPIES, ModelDef, OwnOrigin, Place, Rotation, Seat, Shape,
    StockDef, StockSpec, Transform,
};
pub use operation::{
    METAL_STOCK_TO_LEAVE, MadeFor, Operation, chamfer_reach, engrave_flank, full_width,
};
pub use passes::{
    FeedOptimization, FeedOptimizationSizes, Finishing, FinishingSizes, HolderClearance,
    HolderMode, Passes, StockToLeave, total_tolerance,
};
pub use pick::{FeatureRef, PointRef, Snap};
pub use program::{
    DEFAULT_WCS, Files, JobMachine, PostedFile, PostedOperation, Program, ProgramOf, file_safe,
    is_file_name,
};
pub use resolve::{
    BoreDown, Bound, Centre, ENGRAVE_DEPTH, FINISHING_FEED, FINISHING_PASSES, FINISHING_STEPOVER,
    Feeds, HeightsUsed, LEAD_SIZE, LinkingUsed, MachineSpeeds, Own, PASS_EXTENSION, PassesUsed,
    Pecks, RAMP_FEED, REDUCED_FEED, REDUCED_FEED_DISTANCE, REDUCED_FEED_RADIUS, Reaching, Resolved,
    SPINDLE_SPEED, Share, Spot, ToolUsed, engrave_depth,
};
pub use setup::{Along, BoxOf, Origin, Setup};
pub use split::Part;
pub use stages::WorkStage;
pub use strategy_spec::{
    Compensation, ContourOrder, CutDirection, FaceDirection, GRAIN_FINISH, GRAIN_FINISH_SHOWN,
    GRAIN_SPLIT, PassOrder, ProfileSide, ProjectDirection, REVIEWED, RadialDirection, StandIn,
    StrategySpec, ThreadHand, UNTESTED,
};
pub use tool::{
    Coating, Coolant, DRILL_POINT, Holder, HolderSegment, Preset, SpindleDirection, THREAD_PROFILE,
    ToolFieldError, ToolKind, ToolMaterial, ToolSpec, free_preset_name,
};
pub use tool_numbers::{CutterShape, NotAsLoaded, NumberFrom, TableTool, ToolNumber};
pub use uses::{
    Curves, Depths, HeldClear, HelixSize, Holes, KeepsClear, Leave, Links, PathsRead, Reach, Uses,
    machine_shapes,
};

/// The job file format this build writes. It reads every one before it too,
/// each as this one ([`migrate`]).
pub const JOB_VERSION: u32 = 9;

/// Which camcraft saved a job file, as the file says: `"camcraft 0.11.0"`.
///
/// It is for the person reading the file. Nothing reads it for meaning and no
/// file is refused over it, so two jobs that differ only in it are the same
/// job: it is equal to every other. A file written by hand leaves it out.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(transparent)]
pub struct WrittenBy(Option<String>);

impl WrittenBy {
    /// Saved by `build`.
    pub fn new(build: impl Into<String>) -> Self {
        Self(Some(build.into()))
    }

    /// What the file says saved it, if it says.
    pub fn as_str(&self) -> Option<&str> {
        self.0.as_deref()
    }

    fn is_unsaid(&self) -> bool {
        self.0.is_none()
    }
}

impl PartialEq for WrittenBy {
    /// Always: which camcraft saved a job is not part of what it is.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// A complete job.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    /// The file format; [`JOB_VERSION`].
    pub version: u32,
    /// Which camcraft saved it, where the file says: written on the line
    /// after the format whenever it is saved.
    #[serde(default, skip_serializing_if = "WrittenBy::is_unsaid")]
    pub written_by: WrittenBy,
    /// Chordal tolerance in millimetres. Drives sampling and grid resolution alike,
    /// and how finely STEP models are tessellated.
    #[serde(default = "default_tolerance")]
    pub tolerance: f64,
    /// The unit a formula's bare numbers are in: where one is added to, taken
    /// from or compared with a length, and what one comes to put into a
    /// length or a feed (the unit a minute); and the unit the checks and the
    /// operations say their lengths, places and feeds in. Millimetres where
    /// the file does not say. Every number the file holds is in millimetres
    /// (mm/min, degrees) whatever it says.
    #[serde(default = "LengthUnit::mm", skip_serializing_if = "LengthUnit::is_mm")]
    pub unit: LengthUnit,
    /// Its variables, by name: a number or a formula each, read by name in any
    /// formula of the job's ([`Variable`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, Variable>,
    /// The job's own cutters, by name: copies, never links to a library, so the job
    /// still cuts what was verified after the library changes.
    #[serde(default)]
    pub tools: BTreeMap<String, ToolSpec>,
    /// The shapes machined: design files, and boxes.
    #[serde(default, rename = "model")]
    pub models: Vec<ModelDef>,
    /// Material and the parts laid out in it.
    #[serde(default, rename = "layout", skip_serializing_if = "Vec::is_empty")]
    pub layouts: Vec<Layout>,
    /// Setups, in the order they are machined.
    #[serde(default, rename = "setup")]
    pub setups: Vec<Setup>,
    /// The machines it is cut on, each with its programs.
    #[serde(default, rename = "machine", skip_serializing_if = "Vec::is_empty")]
    pub machines: Vec<JobMachine>,
}

impl Default for Job {
    /// An empty job at the current format.
    fn default() -> Self {
        Self {
            version: JOB_VERSION,
            written_by: WrittenBy::default(),
            tolerance: NEW_JOB_TOLERANCE,
            unit: LengthUnit::Mm,
            variables: BTreeMap::new(),
            tools: BTreeMap::new(),
            models: Vec::new(),
            layouts: Vec::new(),
            setups: Vec::new(),
            machines: Vec::new(),
        }
    }
}

/// The tolerance a job made in the app starts with: fine enough for router work,
/// and quick to run. It is always written to the file.
pub const NEW_JOB_TOLERANCE: f64 = 0.05;

/// The tolerance a job made in the app with a stock of metal starts with, or
/// takes when a stock is made a metal before it has operations
/// ([`Job::fit_tolerance_to_metal`], [decision 0083]): parts in metal are
/// held to hundredths.
///
/// [decision 0083]: ../../../docs/decisions/0083-metals.md
pub const METAL_TOLERANCE: f64 = 0.01;

/// The tolerance of a job file that leaves it out: finer than a new job's, since
/// a file written by hand said nothing, and finer is the safe side to err on.
fn default_tolerance() -> f64 {
    0.01
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

// Serde's `skip_serializing_if` hands the field by reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_yes(b: &bool) -> bool {
    *b
}

fn yes() -> bool {
    true
}

/// What a model removed was taken out of, by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TakenOutOf {
    /// The setups that machined it or had a pick on it.
    pub setups: Vec<String>,
    /// The layouts it was a part of.
    pub layouts: Vec<String>,
    /// The fixtures that were it, which went with it: each its setup's name
    /// and its own.
    pub fixtures: Vec<(String, String)>,
}

impl Job {
    /// Everything that names model `from` names model `to` instead, for when a
    /// model is renamed: the layouts, stocks, setups and fixtures it is in,
    /// and every pick on it.
    pub fn rename_model_refs(&mut self, from: &str, to: &str) {
        let rename = |names: &mut Vec<String>| {
            for n in names.iter_mut().filter(|n| *n == from) {
                *n = to.to_string();
            }
        };
        for layout in &mut self.layouts {
            layout.rename_model(from, to);
        }
        for setup in &mut self.setups {
            rename(&mut setup.models);
            for f in &mut setup.fixtures {
                if let FixtureShape::Model { model, .. } = &mut f.shape
                    && model == from
                {
                    *model = to.to_string();
                }
            }
            if let Origin::Point { point, .. } = &mut setup.origin
                && point.model == from
            {
                point.model = to.to_string();
            }
            for op in &mut setup.operations {
                let s = &mut op.selection;
                let grouped = op.surfaces.groups.iter_mut().flat_map(|g| &mut g.faces);
                for r in s.faces.iter_mut().chain(&mut s.edges).chain(grouped) {
                    if r.model == from {
                        r.model = to.to_string();
                    }
                }
            }
        }
    }

    /// Remove model `name`, and take it out of everything that names it, so
    /// the job is left with nothing that names it: each setup, as
    /// [`Setup::take_model_out`] takes it out, and each layout, as
    /// [`Layout::remove_model`] does; and a fixture that is the model goes
    /// with it, being nothing without it. What it was taken out of, or
    /// `None` where the job has no such model.
    pub fn remove_model(&mut self, name: &str) -> Option<TakenOutOf> {
        let i = self.models.iter().position(|m| m.name == name)?;
        self.models.remove(i);
        // Every setup, not only those that machine it: a pick on it is
        // dangling wherever it is.
        let setups = self
            .setups
            .iter_mut()
            .filter_map(|s| s.take_model_out(name).then(|| s.name.clone()))
            .collect();
        let layouts = self
            .layouts
            .iter_mut()
            .filter_map(|l| l.remove_model(name).then(|| l.name.clone()))
            .collect();
        let mut fixtures = Vec::new();
        for s in &mut self.setups {
            s.fixtures.retain(|f| {
                let gone = f.model() == Some(name);
                if gone {
                    fixtures.push((s.name.clone(), f.name.clone()));
                }
                !gone
            });
        }
        Some(TakenOutOf {
            setups,
            layouts,
            fixtures,
        })
    }

    /// Remove stock `stock` of layout `layout`: the parts its sheet arranged
    /// stand where their transforms put them, one copy each. The models of
    /// those parts, or `None` where the job has no such stock.
    pub fn remove_stock(&mut self, layout: &str, stock: &str) -> Option<Vec<String>> {
        let l = self.layout_mut(layout)?;
        let i = l.stocks.iter().position(|s| s.name == stock)?;
        l.stocks.remove(i);
        let mut freed = Vec::new();
        for p in l
            .parts
            .iter_mut()
            .filter(|p| p.sheet.as_deref() == Some(stock))
        {
            p.sheet = None;
            p.copies = 1;
            p.turns = None;
            p.expressions
                .retain(|k, _| k != "copies" && !k.starts_with("turns."));
            freed.push(p.model.clone());
        }
        Some(freed)
    }

    /// What names model `name`, said as "layout 'board'", "stock 'block' of
    /// layout 'board'", "setup 'top'" or "fixture 'vise' of setup 'top'".
    pub fn model_users(&self, name: &str) -> Vec<String> {
        let layouts = self
            .layouts
            .iter()
            .filter(|l| l.holds(name))
            .map(|l| format!("layout '{}'", l.name));
        let stocks = self.layouts.iter().flat_map(|l| {
            l.stocks
                .iter()
                .filter(|s| s.spec.models().contains(&name))
                .map(|s| format!("stock '{}' of layout '{}'", s.name, l.name))
        });
        let setups = self
            .setups
            .iter()
            .filter(|s| s.models.iter().any(|m| m == name))
            .map(|s| format!("setup '{}'", s.name));
        let fixtures = self.setups.iter().flat_map(|s| {
            s.fixtures
                .iter()
                .filter(|f| f.model() == Some(name))
                .map(|f| format!("fixture '{}' of setup '{}'", f.name, s.name))
        });
        layouts
            .chain(stocks)
            .chain(setups)
            .chain(fixtures)
            .collect()
    }

    /// The layout called `name`.
    pub fn layout(&self, name: &str) -> Option<&Layout> {
        self.layouts.iter().find(|l| l.name == name)
    }

    /// The layout called `name`, to change.
    pub fn layout_mut(&mut self, name: &str) -> Option<&mut Layout> {
        self.layouts.iter_mut().find(|l| l.name == name)
    }

    /// The layout `setup` holds at its first place, where it names one the
    /// job has.
    pub fn layout_of(&self, setup: &Setup) -> Option<&Layout> {
        self.layout(setup.layout()?)
    }

    /// Every layout `setup` holds that the job has, each once, in the order
    /// of its places.
    pub fn layouts_of(&self, setup: &Setup) -> Vec<&Layout> {
        let mut out: Vec<&Layout> = Vec::new();
        for l in setup.places.iter().filter_map(|p| self.layout(&p.layout)) {
            if !out.iter().any(|o| o.name == l.name) {
                out.push(l);
            }
        }
        out
    }

    /// Every stock of every layout, each with its layout, in the job's order.
    pub fn stocks(&self) -> impl Iterator<Item = (&Layout, &StockDef)> {
        self.layouts
            .iter()
            .flat_map(|l| l.stocks.iter().map(move |s| (l, s)))
    }

    /// The tool an operation names, if it names one the job has.
    pub fn tool_for(&self, op: &Operation) -> Option<&ToolSpec> {
        op.tool.as_deref().and_then(|t| self.tools.get(t))
    }

    /// The machine called `name`.
    pub fn machine(&self, name: &str) -> Option<&JobMachine> {
        self.machines.iter().find(|m| m.name == name)
    }

    /// The machine called `name`, to change.
    pub fn machine_mut(&mut self, name: &str) -> Option<&mut JobMachine> {
        self.machines.iter_mut().find(|m| m.name == name)
    }

    /// What the machine called `name` is.
    pub fn spec(&self, name: &str) -> Option<&Machine> {
        self.machine(name).map(|m| &m.spec)
    }

    /// What the machine called `name` is, to change.
    pub fn spec_mut(&mut self, name: &str) -> Option<&mut Machine> {
        self.machine_mut(name).map(|m| &mut m.spec)
    }

    /// What each of its machines is.
    pub fn specs(&self) -> impl Iterator<Item = &Machine> {
        self.machines.iter().map(|m| &m.spec)
    }

    /// What each of its machines is, to change.
    pub fn specs_mut(&mut self) -> impl Iterator<Item = &mut Machine> {
        self.machines.iter_mut().map(|m| &mut m.spec)
    }

    /// The names of its machines.
    pub fn machine_names(&self) -> impl Iterator<Item = &String> {
        self.machines.iter().map(|m| &m.name)
    }

    /// `name`, for a machine of the job other than `except`, or `name (2)` and
    /// on where another is called that: no two share one.
    pub fn free_machine_name(&self, name: &str, except: Option<&str>) -> String {
        let is_free = |n: &String| {
            !self
                .machine_names()
                .any(|taken| taken == n && Some(taken.as_str()) != except)
        };
        std::iter::once(name.to_string())
            .chain((2..).map(|k| format!("{name} ({k})")))
            .find(is_free)
            .unwrap_or_else(|| name.to_string())
    }

    /// Have the machine called `name` be `spec`: the one there is, its
    /// programs kept, or one more, with none.
    pub fn put_machine(&mut self, name: &str, spec: Machine) {
        match self.spec_mut(name) {
            Some(it) => *it = spec,
            None => self.machines.push(JobMachine::new(name, spec)),
        }
    }

    /// The tools machine `machine`'s programs are written with, by name, each
    /// once, in the order they are first cut: those of the operations each
    /// takes of its setup, that the job has.
    pub fn tools_written_by<'a>(&'a self, machine: &JobMachine) -> Vec<&'a str> {
        let mut out: Vec<&str> = Vec::new();
        for entry in &machine.programs {
            let Some(setup) = self.setups.iter().find(|s| s.name == entry.setup) else {
                continue;
            };
            for i in entry.taken(setup) {
                let tool = setup.operations.get(i).and_then(|op| self.tool_name_of(op));
                if let Some(t) = tool
                    && !out.contains(&t)
                {
                    out.push(t);
                }
            }
        }
        out
    }

    /// The name, as the job keeps it, of the tool operation `op` names, where
    /// the job has it.
    fn tool_name_of(&self, op: &Operation) -> Option<&str> {
        let name = op.tool.as_deref()?;
        self.tools.get_key_value(name).map(|(k, _)| k.as_str())
    }

    /// Every program of the job, machine by machine.
    pub fn programs(&self) -> impl Iterator<Item = ProgramOf<'_>> {
        self.machines.iter().flat_map(JobMachine::each)
    }

    /// The program of setup `setup` on the machine called `machine`.
    pub fn program(&self, machine: &str, setup: &str) -> Option<ProgramOf<'_>> {
        let machine = self.machine(machine)?;
        let program = machine.program(setup)?;
        Some(ProgramOf { machine, program })
    }

    /// The machines that cut setup `setup`, in the job's order.
    pub fn machines_cutting<'a>(&'a self, setup: &'a str) -> impl Iterator<Item = &'a JobMachine> {
        self.machines.iter().filter(move |m| m.cuts(setup))
    }

    /// Each machine setup `index` is generated for: each that cuts
    /// it, by name, in the job's order. A setup no machine cuts is generated
    /// once, for none (`None`).
    pub fn machines_of(&self, index: usize) -> Vec<Option<&str>> {
        let Some(setup) = self.setups.get(index) else {
            return Vec::new();
        };
        let mut out: Vec<Option<&str>> = self
            .machines_cutting(&setup.name)
            .map(|m| Some(m.name.as_str()))
            .collect();
        if out.is_empty() {
            out.push(None);
        }
        out
    }

    /// The machine setup `index` is shown as generated for where only one is:
    /// the first that cuts it, if one does.
    pub fn first_machine(&self, index: usize) -> Option<&str> {
        let setup = self.setups.get(index)?;
        Some(self.machines_cutting(&setup.name).next()?.name.as_str())
    }

    /// Everything that names setup `from` names setup `to` instead, for when
    /// a setup is renamed: each program of it, each setup
    /// that starts from it, and the operation boring the pin holes it is
    /// located on.
    pub fn rename_setup_refs(&mut self, from: &str, to: &str) {
        for s in self.machines.iter_mut().flat_map(|o| &mut o.programs) {
            if s.setup == from {
                s.setup = to.to_string();
            }
        }
        for s in &mut self.setups {
            if s.starts_from.as_deref() == Some(from) {
                s.starts_from = Some(to.to_string());
            }
            for op in &mut s.operations {
                if op.locates.as_deref() == Some(from) {
                    op.locates = Some(to.to_string());
                }
            }
        }
    }

    /// Remove setup `name`, and take it out of everything that names it: every
    /// machine, and every setup that starts from it, which starts from
    /// fresh blocks instead, located by its edges, and the pin holes bored for
    /// it. The setups that started from it, or `None` where
    /// the job has no such setup.
    pub fn remove_setup(&mut self, name: &str) -> Option<Vec<String>> {
        let i = self.setups.iter().position(|s| s.name == name)?;
        self.setups.remove(i);
        for o in &mut self.machines {
            o.programs.retain(|s| s.setup != name);
        }
        let started = self
            .setups
            .iter_mut()
            .filter(|s| s.starts_from.as_deref() == Some(name))
            .map(|s| {
                s.starts_from = None;
                // Nothing turned over now, to be located on pins.
                s.locate = Locate::Edges;
                s.name.clone()
            })
            .collect();
        // The holes bored for it, which nothing is located on now.
        self.keep_pin_holes();
        Some(started)
    }

    /// Everything that names operation `from` of setup `setup` names `to`
    /// instead, for when it is renamed: the programs that list it.
    pub fn rename_operation_refs(&mut self, setup: &str, from: &str, to: &str) {
        for s in self.machines.iter_mut().flat_map(|o| &mut o.programs) {
            if s.setup == setup
                && let Some(ops) = &mut s.operations
            {
                for op in ops.iter_mut().filter(|o| *o == from) {
                    *op = to.to_string();
                }
            }
        }
    }

    /// Take operation `name` of setup `setup` out of the programs that
    /// list it, for when it is removed.
    pub fn remove_operation_refs(&mut self, setup: &str, name: &str) {
        for s in self.machines.iter_mut().flat_map(|o| &mut o.programs) {
            if s.setup == setup
                && let Some(ops) = &mut s.operations
            {
                ops.retain(|o| o != name);
            }
        }
    }

    /// The model called `name`.
    pub fn model(&self, name: &str) -> Option<&ModelDef> {
        self.models.iter().find(|m| m.name == name)
    }

    /// The first stock of the layout at `setup`'s first place, which says the
    /// material of all of them (a setup's stocks, at every place, all say the
    /// same material).
    pub fn first_stock(&self, setup: &Setup) -> Option<&StockDef> {
        self.layout_of(setup)?.stocks.first()
    }

    /// Which way the grain of `setup`'s stock runs, in the stock's XY, where
    /// its first stock says (a setup's stocks all say the same material):
    /// what a grain finish lays its lines along, and walls are read against.
    pub fn grain_of(&self, setup: &Setup) -> Option<Grain> {
        self.first_stock(setup)?.material?.grain
    }

    /// The metal `setup`'s stock is, where its first stock says it is one
    /// (a setup's stocks all say the same material): its figures, a steel
    /// that gives no grade taken as mild ([`Metal::of`]).
    ///
    /// [`Metal::of`]: crate::metal::Metal::of
    pub fn metal_of(&self, setup: &Setup) -> Option<&'static crate::metal::Metal> {
        let material = self.first_stock(setup)?.material?;
        crate::metal::Metal::of(material.kind, material.grade)
    }

    /// Whether any of its stocks is a metal.
    pub fn has_metal_stock(&self) -> bool {
        self.stocks()
            .any(|(_, s)| s.material.is_some_and(|m| m.kind.is_metal()))
    }

    /// The tolerance a job starts with, as it is now, in its unit
    /// ([`starting`]): [`METAL_TOLERANCE`] where a stock is a metal, else
    /// [`NEW_JOB_TOLERANCE`], or the round inch values near them in a job in
    /// inches. What the app shows as the job's default.
    pub fn starting_tolerance(&self) -> f64 {
        if self.has_metal_stock() {
            starting::METAL_TOLERANCE.of(self.unit)
        } else {
            starting::TOLERANCE.of(self.unit)
        }
    }

    /// A stock having been made a metal: where no setup has an operation
    /// yet, the job takes a metal's tolerance in its unit
    /// ([`starting::METAL_TOLERANCE`]), or keeps a finer one it has. Once
    /// there are operations, what they were made to is left as it is.
    /// Whether it changed.
    pub fn fit_tolerance_to_metal(&mut self) -> bool {
        let metal = starting::METAL_TOLERANCE.of(self.unit);
        let empty = self.setups.iter().all(|s| s.operations.is_empty());
        if !(empty && self.has_metal_stock() && self.tolerance > metal) {
            return false;
        }
        self.tolerance = metal;
        true
    }

    /// Every model setup `index` needs loaded: the parts of its layout, and
    /// those its fixtures are. Each once, in the job's order.
    pub fn models_for(&self, index: usize) -> Vec<&ModelDef> {
        let Some(setup) = self.setups.get(index) else {
            return Vec::new();
        };
        let mut want: BTreeSet<&str> = BTreeSet::new();
        for layout in setup.places.iter().filter_map(|p| self.layout(&p.layout)) {
            want.extend(layout.models());
        }
        want.extend(setup.fixtures.iter().filter_map(FixtureDef::model));
        self.models
            .iter()
            .filter(|m| want.contains(m.name.as_str()))
            .collect()
    }
}
