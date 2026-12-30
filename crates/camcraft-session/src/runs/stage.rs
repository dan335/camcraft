//! What each stage of a setup's run is worked out from, as keys: one place
//! that reads a job, its tools, its machine and its models to say whether
//! what a run made still stands ([decision 0086]).
//!
//! A run's work is split by what each piece is worked out from ([decision
//! 0017]), and each piece stands while that is unchanged. Each key here is a
//! SHA-256 ([`Key`], written by the engine's [`Writer`]), with its own `what`,
//! over what one piece is worked out from, written out as the fingerprint
//! writes a job ([`crate::posting::fingerprint`]):
//!
//! - `ground`: what shapes every cut of the setup: the tolerance; how each
//!   of its places holds its layout, which of the parts it machines, where
//!   its work zero is and its fixtures; each layout it holds, its parts as
//!   they are placed, laid and stand, and its stocks by name and shape; and
//!   each model as the job defines it but for where its file is, with what
//!   its file said when it was loaded; and, where it bores the holes for
//!   dowel pins or is located on them, the pins, how both setups hold the
//!   block and where the first has its work zero, and how far their tools
//!   reach (decision 0125).
//! - `ready`: the setup laid out: `ground`, its name and the setup it says
//!   it starts from.
//! - `starts`: the material it starts from: what each setup it starts from
//!   ([`Job::starts`]) was read from (its `read`), with the machine its run
//!   was for.
//! - `grid`: the grid the setup's material is simulated on: `ground`, and
//!   the narrowest tool of any of its operations ([`narrowest_tool`]).
//! - `op[i]`: operation `i`'s paths, after the ones before it: `ground`, the
//!   operation and its tool, but for which library tool it is
//!   ([`ToolSpec::as_cut`]); and, where the machine can change its paths
//!   ([`reaches_paths`] of [`machine_shapes`]), the machine, and where the
//!   stock's grain can ([`grain_shapes`]), the grain.
//! - `passes[i]`: its passes before they are linked: as `op[i]` but where
//!   the machine and the grain reach its passes ([`reaches_passes`]); for one
//!   that clears what the operations before it left
//!   ([`Uses::rest`](camcraft_job::Uses::rest)), every operation before
//!   it with its tool; and `starts`, where the material it starts from can
//!   change them ([`start_shapes`]) and in every setup that starts from
//!   others, which is laid out on what they left, its heights and work zero
//!   measured on the stock as it stands ([decision 0108]); and `grid`, where they read the
//!   material on it: one that clears what was left, or one the start shapes
//!   where the setup starts from others.
//! - `after[i]`: the material after operation `i`: `from` and `grid`, then
//!   `op[0]` to `op[i]`, chained.
//! - `left`: the material the setup leaves, as a setup that starts from it
//!   meets it: `ready`, `from`, `grid`, what its stocks are made of, and
//!   every operation as what meets the material it leaves sees it
//!   ([`Operation::seen_after`]), with the machine as it reaches that
//!   material. An operation's feeds are in it only where they can change the
//!   material (decision 0130); a setup's cut tool by tool is its `read`.
//! - `from`: the material it starts from as its cuts meet it: as `starts`,
//!   but each setup's `left`. So a feed changed in a setup leaves what is
//!   made in one that starts from it, which is read again all the same
//!   (`starts`), as whether what it starts from passed is (CC116).
//! - `read`: what is read of the run: `ready`, `starts`, what its stocks are
//!   made of, the machine by name and as it cuts ([`Machine::as_cut`]), its
//!   post as the checks read it, how its programs split it into programs
//!   (CC257), whether the stock is held down from below (CC121), and every
//!   operation with its tool.
//!
//! Beside those, the keys of the finer stages an operation is worked out in
//! ([decision 0127]), which a run is handed with the keep to ask of
//! ([`camcraft_engine::run::Stages`]). None of the keys above is written from
//! them, so those are what they were:
//!
//! - `world`: what the setup's world answers from, the part as the setup
//!   holds it: `ground` without the layouts' tabs, which no question of the
//!   part reads, the setup by name, and `from`.
//! - for each operation ([`StageKeys`]), each written from the operation as
//!   that stage sees it
//!   ([`Operation::seen_by`](camcraft_job::Operation::seen_by)):
//!   `target`, what it cuts; `paths`, its strategy's own paths, with the
//!   tabs only where its strategy plans round them
//!   ([`Uses::rounds_tabs`](camcraft_job::Uses::rounds_tabs)); and
//!   `passes`, its passes ready to link, with the tabs. Each of the last two
//!   ends as `passes[i]` does: the machine and the grain where they reach
//!   it, the operations before one that clears what was left, each as what
//!   meets the material it leaves sees it, `from` and `grid` where they are
//!   read. A setup cut tool by tool has none: there an
//!   operation's passes are laid among the others' of its tool.
//! - `linked[i]`: operation `i` as linked and cut, with the material after
//!   it ([`SetupKeys::linked`]): `ready` and `after[i]`, so the material it
//!   meets and everything it is made from, the machine only where it reaches
//!   it as it reaches `op[i]`. What a run keeps of an operation is asked of
//!   the keep by it.
//!
//! A run is stamped with the keys of what it was given ([`crate::Ran::keys`],
//! made by [`keys`] in [`crate::run_setup_from`]), and a front end asks of
//! the keys of the job as it is now whether it still stands
//! ([`SetupKeys::against`]): the same writing both ways, so what was kept and
//! what is compared cannot be read two ways.
//!
//! The keys live only as long as a session: nothing writes them to a file.
//!
//! [decision 0017]: ../../../../docs/decisions/0017-what-a-run-keeps.md
//! [decision 0086]: ../../../../docs/decisions/0086-a-run-is-kept-by-what-each-stage-is-made-from.md
//! [decision 0108]: ../../../../docs/decisions/0108-the-stock-as-it-stands.md
//! [decision 0127]: ../../../../docs/decisions/0127-everything-costly-is-kept-by-what-it-is-made-from.md

use camcraft_engine::run::{
    grain_shapes, narrowest_tool, reaches_passes, reaches_paths, start_shapes,
};
use camcraft_job::orientation::Orientation;
use camcraft_job::stand::Stand;
use camcraft_job::{
    Files, FixtureDef, Grain, Job, Layout, LayoutPart, LayoutPlace, LengthUnit, Locate, Machine,
    Material, ModelDef, Operation, Origin, Repeat, Rotation, Setup, StockSpec, Tabs, ToolSpec,
    Transform, WorkStage, machine_shapes,
};
use camcraft_post::profile::Profile;
use camcraft_toolpath::keep::{Key, Writer};
use serde::Serialize;

use crate::Models;

/// What every key's `what` begins with: changed with what goes into one, so
/// no key made by an earlier build could be taken for one made now, were
/// keys ever kept longer than a session.
const WHAT: &str = "camcraft stage 4";

/// What shapes every cut of a setup ([`SetupKeys`]'s `ground`).
#[derive(Debug, Serialize)]
struct Ground<'a> {
    tolerance: f64,
    /// The unit the run says lengths in: what an operation's work warns of
    /// names them in it.
    unit: LengthUnit,
    /// Whether its operations are cut tool by tool, which may cut each in
    /// other stock (decision 0122): left out where they are not, so the
    /// keys of every setup that does not are as they were.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    group_by_tool: bool,
    places: Vec<PlaceGiven<'a>>,
    models: &'a [String],
    origin: &'a Origin,
    fixtures: &'a [FixtureDef],
    layouts: Vec<LayoutGiven<'a>>,
    model_defs: Vec<ModelGiven>,
    /// The dowel pins it bores the holes for or is located on, where it does
    /// either (decision 0125).
    #[serde(skip_serializing_if = "Option::is_none")]
    pins: Option<PinsGiven<'a>>,
}

/// What the pin holes a setup bores, or the pins it is located on, are
/// worked out from (decision 0125): the pins, how the setup that bores
/// them and the one located on them each hold the block and where the
/// first has its work zero, which the second's X and Y follow, and how far
/// the tools either cuts with reach beside a model.
#[derive(Debug, Serialize)]
struct PinsGiven<'a> {
    locate: &'a Locate,
    bored: SetupGiven<'a>,
    located: SetupGiven<'a>,
    reach: f64,
}

/// How a setup holds its block, as the pins read it.
#[derive(Debug, Serialize)]
struct SetupGiven<'a> {
    places: Vec<PlaceGiven<'a>>,
    models: &'a [String],
    origin: &'a Origin,
}

impl<'a> SetupGiven<'a> {
    fn of(setup: &'a Setup) -> Self {
        Self {
            places: setup
                .places
                .iter()
                .map(|p| PlaceGiven {
                    orientation: &p.orientation,
                    position: &p.position,
                })
                .collect(),
            models: &setup.models,
            origin: &setup.origin,
        }
    }
}

/// What the pins setup `index` of `job` bores the holes for, or is located
/// on, are worked out from: `None` where it does neither.
fn pins_given(job: &Job, index: usize) -> Option<PinsGiven<'_>> {
    let (bored, located) = match job.pinned_from(index) {
        Some(from) => (from, index),
        None => {
            let (_, located) = job.pin_holes_of(index)?;
            (job.pinned_from(located).filter(|&f| f == index)?, located)
        }
    };
    let (b, l) = (job.setups.get(bored)?, job.setups.get(located)?);
    Some(PinsGiven {
        locate: &l.locate,
        bored: SetupGiven::of(b),
        located: SetupGiven::of(l),
        reach: job.pin_reach(bored, located),
    })
}

/// How a setup holds a layout at one of its places: the layout's own is in
/// [`LayoutGiven`], so a layout renamed is the same ground.
#[derive(Debug, Serialize)]
struct PlaceGiven<'a> {
    orientation: &'a Orientation,
    position: &'a [f64; 3],
}

/// A layout a setup holds, as its cuts are shaped by it: its parts and its
/// stocks, by name and shape. Every field of the layout is named, so one
/// added to `Layout` has to be decided on here.
#[derive(Debug, Serialize)]
struct LayoutGiven<'a> {
    parts: Vec<PartGiven<'a>>,
    stocks: Vec<(&'a str, &'a StockSpec)>,
    tabs: Option<&'a Tabs>,
}

impl<'a> LayoutGiven<'a> {
    fn of(layout: &'a Layout, models: &Models<'_>) -> Self {
        let Layout {
            // Its places say which they hold; it lays out the same whatever
            // it is called.
            name: _,
            parts,
            stocks,
            tabs,
        } = layout;
        Self {
            parts: parts
                .iter()
                .map(|p| PartGiven::of(&layout.name, p, models))
                .collect(),
            stocks: stocks.iter().map(|s| (s.name.as_str(), &s.spec)).collect(),
            tabs: tabs.as_ref(),
        }
    }
}

/// A part of a layout as a run is given it: its model, where it is placed,
/// the sheet that lays it, its copies and turns, and where its copies stand,
/// where that is known. Every field of the part is named, so one added to
/// `LayoutPart` has to be decided on here.
#[derive(Debug, Serialize)]
struct PartGiven<'a> {
    model: &'a str,
    transform: &'a Transform,
    sheet: Option<&'a str>,
    copies: u32,
    turns: Option<&'a Rotation>,
    /// Its row or grid, left out where it is one copy, as a job file leaves
    /// it out, so a key made before parts repeated is the same.
    #[serde(skip_serializing_if = "is_one_copy")]
    repeat: &'a Repeat,
    /// Each copy's turn in degrees and its offset.
    stands: Option<Vec<[f64; 4]>>,
}

/// Whether `r` is a part's one copy, as a job file leaves it out.
fn is_one_copy(r: &&Repeat) -> bool {
    **r == Repeat::default()
}

impl<'a> PartGiven<'a> {
    fn of(layout: &str, part: &'a LayoutPart, models: &Models<'_>) -> Self {
        let LayoutPart {
            model,
            transform,
            // What they come to is in the settings they work out, compared.
            expressions: _,
            sheet,
            copies,
            turns,
            repeat,
        } = part;
        let stands = models.arrangement().stands(layout, model).map(|stands| {
            stands
                .iter()
                .map(|s: &Stand| [s.turn.degrees(), s.offset.x, s.offset.y, s.offset.z])
                .collect()
        });
        Self {
            model,
            transform,
            sheet: sheet.as_deref(),
            copies: *copies,
            turns: turns.as_ref(),
            repeat,
            stands,
        }
    }
}

/// A model as a run is given it: as the job defines it but for where its
/// file is, whether it is loaded, and what its file said when it was (none
/// for a box).
#[derive(Debug, Serialize)]
struct ModelGiven {
    model: ModelDef,
    loaded: bool,
    content: Option<String>,
}

impl ModelGiven {
    fn of(def: &ModelDef, models: &Models<'_>) -> Self {
        let loaded = models.get(&def.name);
        Self {
            model: ModelDef {
                path: String::new(),
                ..def.clone()
            },
            loaded: loaded.is_some(),
            content: loaded.and_then(|m| m.content.clone()),
        }
    }
}

/// The setup laid out but for what shapes its cuts ([`SetupKeys`]'s
/// `ready`).
#[derive(Debug, Serialize)]
struct Laid<'a> {
    name: &'a str,
    starts_from: Option<&'a str>,
}

/// What a setup's stocks are made of, each in turn.
#[derive(Debug, Serialize)]
struct MadeOf<'a> {
    stocks: Vec<StockMaterial<'a>>,
}

#[derive(Debug, Serialize)]
struct StockMaterial<'a> {
    material: Option<&'a Material>,
}

/// The machine a run is for, as it cuts: not its name, which cuts nothing, so
/// a machine renamed keeps its toolpaths.
#[derive(Debug, Serialize)]
struct MachineRead {
    machine: Option<Machine>,
}

/// The post the setup is written with on its machine, as the checks read it
/// ([`crate::checks::sense::resolution_of`]): one built in, by name; a profile file,
/// which they do not read, as that alone; none where no machine cuts
/// the setup on that machine.
#[derive(Debug, Serialize)]
struct PostRead<'a> {
    builtin: Option<&'a str>,
    file: bool,
    /// How the machine splits the setup
    /// into programs, which CC257 reads: one for the setup, one for each
    /// operation or one for each tool, its name and the operations it
    /// writes.
    programs: Vec<ProgramsRead<'a>>,
}

/// How a program splits a setup into programs, as CC257 reads it.
#[derive(Debug, Serialize)]
struct ProgramsRead<'a> {
    files: Files,
    file: Option<&'a str>,
    operations: Option<&'a [String]>,
}

/// An operation and the tool it names, as it cuts.
#[derive(Debug, Serialize)]
struct OperationRead<'a> {
    operation: &'a Operation,
    tool: Option<ToolSpec>,
}

/// The grain of a setup's stock, where an operation's moves read it.
#[derive(Debug, Serialize)]
struct GrainRead {
    grain: Option<Grain>,
}

/// What a setup's material's grid is made fine enough for, beside the
/// tolerance and the stock's size, which `ground` holds.
#[derive(Debug, Serialize)]
struct GridRead {
    narrowest_tool: Option<f64>,
}

/// The keys of one operation of a setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OpKeys {
    op: Key,
    passes: Key,
    after: Key,
    /// The stages of its work, each by what it alone is made from.
    stages: StageKeys,
    /// Whether it clears what the operations before it left.
    rest: bool,
}

/// The keys of the stages of one operation's work, each written from the
/// operation as that stage sees it
/// ([`Operation::seen_by`](camcraft_job::Operation::seen_by)), so that
/// a setting that first reaches a later stage leaves an earlier one's key as
/// it was ([decision 0127]).
///
/// [decision 0127]: ../../../../docs/decisions/0127-everything-costly-is-kept-by-what-it-is-made-from.md
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StageKeys {
    /// What it cuts: from where the part sits, its picks and its settings.
    pub target: Key,
    /// Its strategy's own paths: from those, and what else reaches its
    /// passes (the machine and the grain where they do, the operations
    /// before it and the material where it clears what is left).
    pub paths: Key,
    /// Its passes ready to link: from those, the layouts' tabs, and how it
    /// is ordered and smoothed.
    pub passes: Key,
}

/// The keys of what each stage of a setup's run, for a machine, is worked
/// out from (see the module).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupKeys {
    /// The machine, by name, they are for: none for none.
    machine: Option<String>,
    /// Which machine that is, to a setup that starts from this one: by the id
    /// the library knows it by, which a rename keeps, or its name where it has
    /// none.
    which: Option<String>,
    ground: Key,
    ready: Key,
    starts: Key,
    /// What it starts from as its cuts meet it: each setup's `left`.
    from: Key,
    grid: Key,
    ops: Vec<OpKeys>,
    read: Key,
    /// The material it leaves, as a setup that starts from it meets it.
    left: Key,
    /// What the part every operation meets is shaped by: the ground without
    /// its layouts' tabs, and what the setup starts from.
    world: Key,
    /// Whether its operations are cut tool by tool (decision 0122).
    grouped: bool,
}

/// Operation `op` of `job` and the tool it names, as they cut: what each of
/// an operation's keys holds of it. Its fingerprint, as it were, for this
/// session only.
pub fn operation(job: &Job, op: &Operation) -> Key {
    Writer::new(&format!("{WHAT} operation"))
        .text(&OperationRead {
            operation: op,
            tool: job.tool_for(op).map(ToolSpec::as_cut),
        })
        .done()
}

/// Operation `op` of `job` and the tool it names, as stage `stage` of its
/// work sees them: a feed is seen from its passes on (decision 0130).
fn seen_by(job: &Job, op: &Operation, stage: WorkStage) -> Key {
    let shaped = stage < WorkStage::Passes;
    Writer::new(&format!("{WHAT} operation"))
        .text(&OperationRead {
            operation: &op.seen_by(stage),
            tool: job
                .tool_for(op)
                .map(|t| if shaped { t.as_shaping() } else { t.as_cut() }),
        })
        .done()
}

/// Operation `op` of `job` and the tool it names, as what meets the material
/// it leaves sees them ([`Operation::seen_after`]): with its feeds only where
/// they can change that material (decision 0130).
fn seen_after(job: &Job, op: &Operation) -> Key {
    let whole = op.feeds_place_it();
    Writer::new(&format!("{WHAT} operation left"))
        .text(&OperationRead {
            operation: &op.seen_after(),
            tool: job
                .tool_for(op)
                .map(|t| if whole { t.as_cut() } else { t.as_shaping() }),
        })
        .done()
}

/// The keys of what setup `index` of `job` is worked out from, for machine
/// `machine`, by name, or for none, its models as `models` has them (each
/// as loaded, and where its copies stand), starting from the runs whose keys
/// are `starts`, one for each setup it starts from ([`Job::starts`]), in the
/// order they run. `None` for a setup there is not.
pub fn keys(
    job: &Job,
    index: usize,
    machine: Option<&str>,
    models: &Models<'_>,
    starts: &[&SetupKeys],
) -> Option<SetupKeys> {
    let setup = job.setups.get(index)?;
    let ground = ground(job, index, setup, models);
    let ready = ready_of(setup, &ground);
    // The ground without its layouts' tabs, which reach an operation only
    // once its own paths are made, but for one that plans round them; and
    // the tabs.
    let (shape, tabs) = {
        let mut given = given(job, index, setup, models);
        let tabs: Vec<Option<&Tabs>> = given.layouts.iter_mut().map(|l| l.tabs.take()).collect();
        let shape = Writer::new(&format!("{WHAT} shape"))
            .text(&given)
            .text(&Laid {
                name: &setup.name,
                starts_from: setup.starts_from.as_deref(),
            })
            .done();
        let tabs = Writer::new(&format!("{WHAT} tabs")).shown(&tabs).done();
        (shape, tabs)
    };
    let has_starts = !starts.is_empty();
    let starts_from = starts;
    let starts = {
        let mut w = Writer::new(&format!("{WHAT} starts"));
        w.count(starts.len());
        for s in starts {
            w.text(&s.which).key(&s.read);
        }
        w.done()
    };
    // The same as its cuts meet it: what each left, whatever was read of it.
    let from = {
        let mut w = Writer::new(&format!("{WHAT} from"));
        w.count(starts_from.len());
        for s in starts_from {
            w.text(&s.which).key(&s.left);
        }
        w.done()
    };
    let material = Writer::new(&format!("{WHAT} material"))
        .text(&MadeOf {
            stocks: setup
                .places
                .iter()
                .filter_map(|p| job.layout(&p.layout))
                .flat_map(|l| &l.stocks)
                .map(|s| StockMaterial {
                    material: s.material.as_ref(),
                })
                .collect(),
        })
        .done();
    let machine_key = Writer::new(&format!("{WHAT} machine"))
        .text(&MachineRead {
            machine: machine.and_then(|m| job.spec(m)).map(Machine::as_cut),
        })
        .done();
    // What of the machine reaches a strategy's own paths.
    let machine_shape = Writer::new(&format!("{WHAT} machine shape"))
        .text(&MachineRead {
            machine: machine.and_then(|m| job.spec(m)).map(Machine::as_shaping),
        })
        .done();
    let post = Writer::new(&format!("{WHAT} post"))
        .text(&post_read(job, setup, machine))
        .done();
    // The grid the material is simulated on: what shapes every cut, and the
    // narrowest tool; a start carried from other setups lies on its own
    // grid too, which `starts` holds.
    let grid = Writer::new(&format!("{WHAT} grid"))
        .key(&ground)
        .text(&GridRead {
            narrowest_tool: narrowest_tool(job, setup),
        })
        .done();
    let grain = Writer::new(&format!("{WHAT} grain"))
        .text(&GrainRead {
            grain: job.grain_of(setup),
        })
        .done();

    let ops = &setup.operations;
    let each: Vec<Key> = ops.iter().map(|op| operation(job, op)).collect();
    // Each as what meets the material it leaves sees it, and the machine as
    // it reaches the material any of them leaves.
    let each_after: Vec<Key> = ops.iter().map(|op| seen_after(job, op)).collect();
    let machine_after = |ops: &[Operation]| {
        let mut shaped = ops.iter().filter(|o| o.enabled && machine_shapes(o));
        let first = shaped.next()?;
        Some(
            if first.feeds_place_it() || shaped.any(|o| o.feeds_place_it()) {
                &machine_key
            } else {
                &machine_shape
            },
        )
    };
    let mut keys = Vec::with_capacity(ops.len());
    let mut after = Writer::new(&format!("{WHAT} after"))
        .key(&from)
        .key(&grid)
        .done();
    for (i, (op, own)) in ops.iter().zip(&each).enumerate() {
        let reaching = |w: &mut Writer, machine: Option<&Key>, grain_reaches: bool| {
            w.flag(machine.is_some());
            if let Some(machine) = machine {
                w.key(machine);
            }
            w.flag(grain_reaches);
            if grain_reaches {
                w.key(&grain);
            }
        };
        let mut w = Writer::new(&format!("{WHAT} op"));
        w.key(&ground).key(own);
        reaching(
            &mut w,
            reaches_paths(ops, i, machine_shapes).then_some(&machine_key),
            reaches_paths(ops, i, grain_shapes),
        );
        let op_key = w.done();

        let rest = op.strategy.uses().rest;
        // From the same material, where that can change them.
        let from_start = start_shapes(op);
        // A setup that starts from others is laid out on what they left
        // (decision 0108): its work zero and every height are measured on
        // the stock as it stands, so what they left reaches every one of
        // its passes. Its paths are held to it by `starts` as the run is.
        let reached = from_start || has_starts;
        // On the same grid, where they read the material on it: the material
        // as it stands for a clearing of what was left, and for a clearing
        // that reads a start, that start.
        let on_grid = rest || (from_start && has_starts);
        // The machine as stage `stage` of its work reads it: whole where it
        // reaches its passes; its own paths read only what of it shapes
        // them, but for how it reached the operations before one that
        // clears what they left.
        let before = ops.get(..i).filter(|_| rest).unwrap_or_default();
        let machine_seen = |stage: WorkStage| match machine_after(before) {
            Some(after) if after == &machine_key || !machine_shapes(op) => Some(after),
            _ if !machine_shapes(op) => None,
            _ if stage >= WorkStage::Passes => Some(&machine_key),
            _ => Some(&machine_shape),
        };
        // What reaches an operation's work beside itself and the ground: the
        // machine as it reads it, the operations before it that left what it
        // clears, and what its setup starts from.
        let beside = |w: &mut Writer, machine: Option<&Key>, before: &[Key], starts: &Key| {
            reaching(w, machine, reaches_passes(ops, i, grain_shapes));
            w.flag(rest);
            if rest {
                // After the same operations.
                w.count(i);
                for before in before.iter().take(i) {
                    w.key(before);
                }
            }
            w.flag(reached);
            if reached {
                w.key(starts);
            }
            w.flag(on_grid);
            if on_grid {
                w.key(&grid);
            }
        };
        let mut w = Writer::new(&format!("{WHAT} passes"));
        w.key(&ground).key(own);
        beside(
            &mut w,
            reaches_passes(ops, i, machine_shapes).then_some(&machine_key),
            &each,
            &starts,
        );
        let passes = w.done();

        // The stages of its work (decision 0127), each from the operation as
        // that stage sees it, on the ground without the tabs; with the tabs
        // where they reach it: its passes, and the paths of one that plans
        // round them.
        let staged = |what: &str, stage: WorkStage, tabbed: bool| {
            let mut w = Writer::new(&format!("{WHAT} {what}"));
            w.key(&shape).key(&seen_by(job, op, stage));
            w.flag(tabbed);
            if tabbed {
                w.key(&tabs);
            }
            beside(&mut w, machine_seen(stage), &each_after, &from);
            w.done()
        };
        let rounds = op.strategy.uses().rounds_tabs();
        let stages = StageKeys {
            // What it cuts is found from its picks and where the part sits,
            // which what the setup starts from decides with the ground.
            target: Writer::new(&format!("{WHAT} target"))
                .key(&shape)
                .key(&seen_by(job, op, WorkStage::Paths))
                .key(&from)
                .done(),
            paths: staged("paths", WorkStage::Paths, rounds),
            passes: staged("planned", WorkStage::Passes, true),
        };

        after = Writer::new(&format!("{WHAT} after"))
            .key(&after)
            .key(&op_key)
            .done();
        keys.push(OpKeys {
            op: op_key,
            passes,
            after,
            stages,
            rest,
        });
    }

    let mut w = Writer::new(&format!("{WHAT} read"));
    w.key(&ready)
        .key(&starts)
        .key(&grid)
        .key(&material)
        .key(&machine_key)
        .key(&post)
        // Whether it is held down from below: CC121 fails or notes by it.
        .flag(setup.held_from_below)
        .count(each.len());
    for k in &each {
        w.key(k);
    }
    // The checks and the report name the machine.
    let left_read = w.done();
    let read = Writer::new(&format!("{WHAT} read, named"))
        .key(&left_read)
        .text(&machine)
        .done();
    let world = Writer::new(&format!("{WHAT} world"))
        .key(&shape)
        .key(&from)
        .done();
    // What a setup that starts from this one meets: as it is read, but each
    // operation, the machine and what it started from itself as they reach
    // the material it leaves. Cut tool by tool, all of it.
    let left = if setup.group_by_tool {
        left_read
    } else {
        let mut w = Writer::new(&format!("{WHAT} left"));
        w.key(&ready).key(&from).key(&grid).key(&material);
        let machine = machine_after(ops);
        w.flag(machine.is_some());
        if let Some(machine) = machine {
            w.key(machine);
        }
        w.count(each_after.len());
        for k in &each_after {
            w.key(k);
        }
        w.done()
    };
    Some(SetupKeys {
        machine: machine.map(str::to_string),
        which: machine.map(|m| {
            let id = job.spec(m).and_then(|spec| spec.id.as_deref());
            id.unwrap_or(m).to_string()
        }),
        ground,
        ready,
        starts,
        from,
        grid,
        ops: keys,
        read,
        left,
        world,
        grouped: setup.group_by_tool,
    })
}

/// What setup `index` of `job` is laid out from, its models as `models` has
/// them: its `ready` key ([`SetupKeys::ready`]), which nothing of the
/// setups it starts from decides. `None` for a setup there is not.
pub fn ready(job: &Job, index: usize, models: &Models<'_>) -> Option<Key> {
    let setup = job.setups.get(index)?;
    Some(ready_of(setup, &ground(job, index, setup, models)))
}

fn ready_of(setup: &Setup, ground: &Key) -> Key {
    Writer::new(&format!("{WHAT} ready"))
        .key(ground)
        .text(&Laid {
            name: &setup.name,
            starts_from: setup.starts_from.as_deref(),
        })
        .done()
}

/// Whether operation `a` of job `then` and operation `b` of job `now`, each
/// with the tool it names there, cut alike: what their [`operation`] keys
/// say, asked without writing either out, for what is asked every frame.
pub fn cut_alike((then, a): (&Job, &Operation), (now, b): (&Job, &Operation)) -> bool {
    a == b
        && match (then.tool_for(a), now.tool_for(b)) {
            (Some(x), Some(y)) => x.cuts_as(y),
            (x, y) => x.is_none() && y.is_none(),
        }
}

/// What shapes every cut of setup `setup`, at `index` in `job`, its models
/// as `models` has them. Every field of the setup is named, so one added to
/// `Setup` has to be decided on here.
fn ground(job: &Job, index: usize, setup: &Setup, models: &Models<'_>) -> Key {
    Writer::new(&format!("{WHAT} ground"))
        .text(&given(job, index, setup, models))
        .done()
}

/// What [`ground`] is written from.
fn given<'a>(job: &'a Job, index: usize, setup: &'a Setup, models: &Models<'_>) -> Ground<'a> {
    let Setup {
        // `ready`'s, which lays out the same whatever it is named.
        name: _,
        places,
        models: model_names,
        // What it starts from is the material's, not the ground's.
        starts_from: _,
        group_by_tool,
        origin,
        // What they come to is in the settings they work out, compared.
        expressions: _,
        // Laid out with the part, and every operation keeps clear of them.
        fixtures,
        // Read only by the checks (CC121): `read`'s.
        held_from_below: _,
        // Where the block stands, located on pins: `pins`.
        locate: _,
        // Each its own key's.
        operations: _,
    } = setup;
    Ground {
        tolerance: job.tolerance,
        unit: job.unit,
        group_by_tool: *group_by_tool,
        places: places
            .iter()
            .map(|p: &LayoutPlace| PlaceGiven {
                orientation: &p.orientation,
                position: &p.position,
            })
            .collect(),
        models: model_names,
        origin,
        fixtures,
        layouts: places
            .iter()
            .filter_map(|p| job.layout(&p.layout))
            .map(|l| LayoutGiven::of(l, models))
            .collect(),
        model_defs: job
            .models_for(index)
            .into_iter()
            .map(|m| ModelGiven::of(m, models))
            .collect(),
        pins: pins_given(job, index),
    }
}

/// The post `setup` of `job` is written with on machine `machine`, as the
/// checks read it ([`PostRead`]).
fn post_read<'a>(job: &'a Job, setup: &'a Setup, machine: Option<&str>) -> PostRead<'a> {
    let programs = job
        .machines
        .iter()
        .filter(|o| Some(o.name.as_str()) == machine)
        .flat_map(|o| {
            o.programs
                .iter()
                .filter(|e| e.setup == setup.name)
                .map(move |e| ProgramsRead {
                    files: o.files,
                    file: e.file.as_deref(),
                    operations: e.operations.as_deref(),
                })
        })
        .collect();
    let post = job
        .machines_cutting(&setup.name)
        .find(|o| Some(o.name.as_str()) == machine)
        .map(|o| o.spec.post.as_str());
    match post {
        Some(name) if Profile::builtin(name).is_some() => PostRead {
            builtin: Some(name),
            file: false,
            programs,
        },
        Some(_) => PostRead {
            builtin: None,
            file: true,
            programs,
        },
        None => PostRead {
            builtin: None,
            file: false,
            programs,
        },
    }
}

impl SetupKeys {
    /// The machine, by name, they are for.
    pub fn machine(&self) -> Option<&str> {
        self.machine.as_deref()
    }

    /// The same, for the machine called `name` now: it was renamed.
    pub(super) fn called(&self, name: &str) -> Self {
        Self {
            machine: Some(name.to_string()),
            ..self.clone()
        }
    }

    /// How many operations the setup had.
    pub fn operations(&self) -> usize {
        self.ops.len()
    }

    /// What the setup is laid out from: where its part and stock sit.
    pub fn ready(&self) -> Key {
        self.ready
    }

    /// What operation `i`'s passes, before they are linked, are worked out
    /// from: `None` past the last.
    pub fn passes(&self, i: usize) -> Option<Key> {
        self.ops.get(i).map(|o| o.passes)
    }

    /// What the material after operation `i` is worked out from: `None` past
    /// the last.
    pub fn after(&self, i: usize) -> Option<Key> {
        self.ops.get(i).map(|o| o.after)
    }

    /// What is read of the run: everything it was made from.
    pub fn read(&self) -> Key {
        self.read
    }

    /// What the part every operation meets is shaped by: what the setup's
    /// world keeps its answers under
    /// ([`World`](camcraft_engine::world::World)).
    pub fn world(&self) -> Key {
        self.world
    }

    /// The keys of the stages of operation `i`'s work: `None` past the
    /// last, and where the setup is cut tool by tool, since an operation
    /// that clears what is left then clears what operations listed after it
    /// left too, which its keys do not hold (decision 0122).
    pub fn stages(&self, i: usize) -> Option<StageKeys> {
        self.ops.get(i).filter(|_| !self.grouped).map(|o| o.stages)
    }

    /// Whether operation `i` clears what the operations before it left.
    pub fn clears_rest(&self, i: usize) -> bool {
        self.ops.get(i).is_some_and(|o| o.rest)
    }

    /// What operation `i` as linked and cut, with the material after it, is
    /// kept under in a keep: the setup as laid out, and the material after
    /// it (`after[i]`), which holds the material it meets, it and its tool,
    /// and the machine and the grain only where they reach it, as `op[i]`
    /// holds them. So a run for one machine finds what a run for another
    /// linked where the machine cannot change it. `None` past the last.
    pub fn linked(&self, i: usize) -> Option<Key> {
        self.ops.get(i).map(|o| self.linked_after(&o.after))
    }

    /// The same, but with the setups it starts from as they are in `then`,
    /// the keys of the setup as it is now for another machine: what a run
    /// for that machine kept it under, where its run was taken as these
    /// take it ([`Against::starting_as`]). A setup that starts from no
    /// other starts from the same whatever the machine, so its keys are
    /// these.
    pub fn linked_starting_as(&self, i: usize, then: &SetupKeys) -> Option<Key> {
        let mut after = Writer::new(&format!("{WHAT} after"))
            .key(&then.from)
            .key(&self.grid)
            .done();
        for o in self.ops.get(..=i)? {
            after = Writer::new(&format!("{WHAT} after"))
                .key(&after)
                .key(&o.op)
                .done();
        }
        Some(self.linked_after(&after))
    }

    fn linked_after(&self, after: &Key) -> Key {
        Writer::new(&format!("{WHAT} linked"))
            .key(&self.ready)
            .key(after)
            .done()
    }

    /// These, the keys of a job as it is now, against `kept`, the keys of
    /// what a run was made from: what of that run still stands.
    pub fn against<'a>(&'a self, kept: &'a SetupKeys) -> Against<'a> {
        Against {
            now: self,
            kept,
            starts_now: self,
        }
    }
}

/// The keys of a job as it is now against those a run was made from
/// ([`SetupKeys::against`]): what of the run still stands.
#[derive(Debug, Clone, Copy)]
pub struct Against<'a> {
    now: &'a SetupKeys,
    kept: &'a SetupKeys,
    /// The keys whose `starts` the run's are held to: the ones now, for the
    /// machine the run was for.
    starts_now: &'a SetupKeys,
}

impl<'a> Against<'a> {
    /// The same, but with the setups it starts from held to those of `now`,
    /// the keys of the job as it is now for the machine the run was for,
    /// where these are for another: a run for one machine whose operations a
    /// run for another takes starts from what the setups it starts from left
    /// for the first.
    #[must_use]
    pub fn starting_as(self, now: &'a SetupKeys) -> Self {
        Self {
            starts_now: now,
            ..self
        }
    }

    /// Whether everything the run was made from is as it is now, so that
    /// what is read of it, its checks among it, stands.
    pub fn read_stands(&self) -> bool {
        self.now.read == self.kept.read
    }

    /// Whether operation `i`'s paths, as the run made them, stand: what
    /// shapes every cut, it, its tool, and the machine and the grain where
    /// they reach it, as they are now. What is before it is the caller's to
    /// ask.
    pub fn op_stands(&self, i: usize) -> bool {
        match (self.now.ops.get(i), self.kept.ops.get(i)) {
            (Some(now), Some(kept)) => now.op == kept.op,
            _ => false,
        }
    }

    /// Whether the setup is laid out as the run had it, and starts from the
    /// same material.
    fn laid_alike(&self) -> bool {
        self.now.ready == self.kept.ready
            && self.starts_now.starts == self.kept.starts
            && self.now.grid == self.kept.grid
    }

    /// Whether each operation of the setup now stands as the run made it
    /// ([`Against::op_stands`]), laid out as it was, from the same material:
    /// one for each operation it has now.
    pub fn standing(&self) -> Vec<bool> {
        let laid = self.laid_alike();
        (0..self.now.ops.len())
            .map(|i| laid && self.op_stands(i))
            .collect()
    }

    /// The first of the run's operations that would cut otherwise now:
    /// changed, retooled or removed, or the machine or grain changed where it
    /// reaches it; the first of all where what shapes every cut changed, or
    /// the material it starts from. `None` where each would cut the same,
    /// one added after them all included.
    pub fn first_changed(&self) -> Option<usize> {
        if self.now.ground != self.kept.ground
            || self.starts_now.starts != self.kept.starts
            || self.now.grid != self.kept.grid
        {
            return Some(0);
        }
        (0..self.kept.ops.len()).find(|&i| !self.op_stands(i))
    }

    /// The first of the first `made` operations of the run whose paths do
    /// not stand ([`Against::op_stands`]): from there on, none of them does.
    /// What it starts from changed takes none of them out: each may well
    /// stand, and the run stays, out of date, until it is made again.
    pub fn first_gone(&self, made: usize) -> Option<usize> {
        (0..made).find(|&i| !self.op_stands(i))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests_setups;
