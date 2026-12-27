//! What the viewport draws, built on the CPU from a finished run.
//!
//! Pure data, so the rules can be tested without a GPU:
//!
//! - **Segments are the program in machine order.** Each joins two consecutive
//!   moves of one operation, and its index in the list *is* its order, which is
//!   what the playhead walks.
//! - **Segments never join operations.** Between two operations is a tool change,
//!   not a move, and drawing a line there would show a traverse that never happens.
//! - **The cutter is the job's own tool,** revolved from its real profile, with the
//!   tip at the origin because the tip is the point the engine controls, and
//!   with its shank and what holds it, as the run checks them.
//! - **Each move keeps what the tool did on it** ([`Cut`]): whether it met
//!   material, its chip, how deep and wide it cut, what it took and how fast
//!   the machine went; and each operation its chips in all ([`OpChips`]).

mod cut;

use camcraft_core::cutter::assembly::Assembly;
use camcraft_core::fixtures::{Fixtures, Held};
use camcraft_core::job::{Job, Machine, Material, Motion, Setup, ToolSpec};
use camcraft_core::load::power::{Beam, Law, Power};
use camcraft_core::load::sense::{Asked, Sense};
use camcraft_core::load::{Chips, Engagement, GrainFigures, GrainReading, SurfaceTravel};
use camcraft_core::path::grain::Eased;
use camcraft_core::path::grain::ways::Ways;
use camcraft_core::path::motion::{Planned, Reached, plan};
use camcraft_core::path::toolpath::{MoveKind, MoveRole, Toolpath};
use camcraft_core::path::walls::WallCount;
use camcraft_core::run::replay::Position;
use camcraft_core::run::{OperationResult, PLUNGE_RATIO, SetupResult, StrategyDetail};
use camcraft_core::setup::PlacedFixture;
use camcraft_core::strategy::drilling::hole_bottoms;
use camcraft_geom::heightmap::narrow;
use camcraft_geom::mesh::Aabb;
use glam::{DVec3, Vec3};
use rayon::prelude::*;

use crate::ui::tool_profile::tip_profile;
use crate::view::shading::{self, ShadeCounts};

pub use cut::{Chipped, Contact, Cut, OpChips, OpPower, Powered};
#[cfg(test)]
pub use cut::{RATE_OVER, stretches};

/// One move, drawn from where the tool was to where it went: straight, or
/// round an arc.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    /// Where the tool was.
    pub a: DVec3,
    /// Where the move took it.
    pub b: DVec3,
    /// Straight, or the arc it follows.
    pub kind: MoveKind,
    /// Why the move exists.
    pub role: MoveRole,
    /// Which operation, from zero.
    pub op: u32,
    /// Feed, for the readout; `None` for a rapid.
    pub feed: Option<f64>,
    /// Machining time at the end of this move, in seconds from the start:
    /// its pause, where it has one, included.
    pub ends_at: f64,
    /// How long the tool stands still at its end once it is there, in
    /// seconds, within its time: a drilling's pause at the bottom of a hole.
    pub paused: f64,
    /// What the tool did on it.
    pub cut: Cut,
}

/// How closely an arc is drawn, in millimetres: finer than a pixel at any zoom
/// a part is looked at.
pub const ARC_DRAWN: f64 = 0.005;

impl Segment {
    /// How long the tool moves along it, in seconds, where it starts
    /// `start` seconds into the program: its time less its pause.
    pub fn moving(&self, start: f64) -> f64 {
        self.ends_at - start - self.paused
    }

    /// Where the tool is a fraction `t` of the way along.
    pub fn point_at(&self, t: f64) -> DVec3 {
        match self.kind {
            MoveKind::Linear => self.a.lerp(self.b, t),
            MoveKind::Arc(arc) => arc.point_at(self.a, self.b, t),
        }
    }

    /// How far the tool goes.
    pub fn length(&self) -> f64 {
        match self.kind {
            MoveKind::Linear => self.a.distance(self.b),
            MoveKind::Arc(arc) => arc.length(self.a, self.b),
        }
    }

    /// The straight pieces it is drawn as, end to end from `a` to `b`.
    pub fn pieces(&self) -> Vec<(DVec3, DVec3)> {
        match self.kind {
            MoveKind::Linear => vec![(self.a, self.b)],
            MoveKind::Arc(arc) => {
                let mut at = self.a;
                arc.chords(self.a, self.b, ARC_DRAWN)
                    .into_iter()
                    .map(|p| (std::mem::replace(&mut at, p), p))
                    .collect()
            }
        }
    }
}

/// Rapid rate assumed for machining time where the machine it is generated for
/// does not say how it moves, in mm/min. Times are labelled as estimates for this reason.
pub const ASSUMED_RAPID: f64 = 5000.0;

/// A cutting move that drops further than its operation allows while barely
/// advancing: a plunge at cutting feed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Steep {
    /// Its index in [`Scene::segments`].
    pub index: usize,
    /// Which operation, from zero.
    pub op: usize,
    /// How far it drops in all, in millimetres.
    pub drop: f64,
    /// Where it ends.
    pub at: DVec3,
}

/// One operation's share of the program.
#[derive(Debug, Clone)]
pub struct OpSpan {
    /// Its name.
    pub name: String,
    /// Its tool's name in the job, where it names one.
    pub tool: Option<String>,
    /// Index of its first segment.
    pub first: usize,
    /// How many segments it has.
    pub count: usize,
    /// Its cutter, as triangles, tip at the origin.
    pub cutter: Vec<[Vec3; 3]>,
    /// How long it would take at the set feeds, in seconds, where the
    /// scene is timed on a machine that says how it moves.
    pub asked: Option<f64>,
    /// Its tool's diameter, in millimetres: what a depth of cut is measured
    /// against.
    pub diameter: f64,
    /// Its chips in all, or why it has none.
    pub chips: Chipped,
    /// What it asks of the spindle and the tool in all, in a metal, or why
    /// it has none.
    pub power: Powered,
    /// Whether its path makes sense, measure by measure, where the run read
    /// what its tool met ([`Sense`]).
    pub sense: Option<Sense>,
    /// How far it cuts with the grain, neither or against it, where the
    /// stock gives one and it finishes a surface ([`GrainReading`]).
    pub grain: Option<GrainFigures>,
    /// What *Use grain direction* did, its feeds eased against the grain,
    /// where it is on and the stock gives one.
    pub eased: Option<Eased>,
    /// What *Use grain direction* did to its closed passes round walls:
    /// started on long grain, the weak corners cut first.
    pub walls: Option<WallCount>,
    /// What *Use grain direction* did to a finish that cuts both ways: its
    /// stretches cut conventional against the grain turned to climb.
    pub ways: Option<Ways>,
}

/// One operation as a scene is built from it ([`Scene::add_operation`]).
pub(crate) struct Made<'a> {
    /// Its name.
    pub name: &'a str,
    /// Its path.
    pub path: &'a Toolpath,
    /// What its tool met, where the run read it.
    pub met: Option<&'a Engagement>,
    /// Its spindle speed.
    pub rpm: u32,
    /// Its tool, where the job has it.
    pub tool: Option<&'a ToolSpec>,
    /// Its tool's name in the job, where it names one.
    pub tool_name: Option<&'a str>,
    /// The machine it is cut on, whose nose holds a tool with no holder of its
    /// own, or on a tool changer stands above its holder.
    pub machine: Option<&'a Machine>,
    /// How far a continuous descent may go before it is steep.
    pub allowance: f64,
    /// How the machine moves, where the machine it is generated for says.
    pub motion: Option<&'a Motion>,
    /// What the operation asks that the sense measures hold it to.
    pub asked: Option<Asked>,
    /// What the stock is made of, where it says: the chips are held to its
    /// kind's window, a metal's for its grade and the tool's material, or
    /// hardwood's ([decision 0061], decision 0083).
    ///
    /// [decision 0061]: ../../../../docs/decisions/0061-what-the-stock-is-made-of.md
    pub material: Option<Material>,
    /// Its tool held over the setup's fixtures as the moves between cuts are
    /// planned round them, where it has some: a lift a fixture forced is not
    /// one that could have stayed down
    /// ([`camcraft_session::checks::sense::held_over`]).
    pub fixtures: Option<&'a Held<'a>>,
    /// How far its tool may bend at the tip, in millimetres, in a metal
    /// ([`camcraft_session::checks::power::bend_limit_of`]).
    pub bend_limit: f64,
    /// How long it stands still at the bottom of each hole, in seconds,
    /// where no move holds it: a drilling's pause ([`dwell`]).
    pub dwell: f64,
    /// How it meets the stock's grain, where the stock gives one and it
    /// finishes a surface ([decision 0097]).
    ///
    /// [decision 0097]: ../../../../docs/decisions/0097-cut-by-the-grain.md
    pub grain: Option<&'a GrainReading>,
    /// What easing its feeds against the grain did, where it was asked.
    pub eased: Option<Eased>,
    /// How its travel meets the surfaces it makes, where it finishes one:
    /// which side it cuts on is read there, as the checks read it (CC244).
    pub surface: Option<&'a SurfaceTravel>,
    /// What reading its closed passes round walls against the grain came
    /// to, where it was asked.
    pub walls: Option<WallCount>,
    /// What turning it by the grain did, where it was asked.
    pub ways: Option<Ways>,
}

/// Everything drawn after a run, beyond the part itself.
#[derive(Debug, Clone, Default)]
pub struct Scene {
    /// Every move of every operation, in machine order.
    pub segments: Vec<Segment>,
    /// Each operation's range of `segments`.
    pub ops: Vec<OpSpan>,
    /// Segments per role, indexed as [`crate::view::roles::ROLES`].
    pub role_counts: [usize; 8],
    /// Continuous cutting descents steeper than [`PLUNGE_RATIO`] and deeper than
    /// their operation's `max_cut_step`, each at its last move: deepest first, the
    /// order they are listed in, and in machine order among equals.
    pub steep: Vec<Steep>,
    /// The machine the moves are timed on, where the job says how it moves:
    /// then each move takes as long as it does on it, speeding up and slowing
    /// down; otherwise as long as its length at its feed.
    pub machine: Option<String>,
    /// What the stock is made of, where it says: what the chips are held to
    /// the window of, hardwood's where it does not.
    pub material: Option<Material>,
    /// Segments in each class of each measure the path can be coloured by
    /// ([`shading`]).
    pub shade_counts: ShadeCounts,
    /// Whether the stock gives a grain level in the setup: never in a
    /// metal. Only then can the path be coloured by it.
    pub grained: bool,
}

/// Where the program stands: `shown` whole segments made, and `fraction` of the
/// next one. The one position everything is drawn from: the paths up to it, the
/// cutter on it, the material as it stands there, and the clock.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Playhead {
    /// Segments made, in machine order.
    pub shown: usize,
    /// How far along segment `shown` the tool is, from 0 up to but not 1.
    pub fraction: f64,
}

impl Playhead {
    /// After `shown` whole segments.
    pub fn at(shown: usize) -> Self {
        Self {
            shown,
            fraction: 0.0,
        }
    }
}

/// Where the playhead stands: the last move shown.
#[derive(Debug, Clone, PartialEq)]
pub struct AtMove<'a> {
    /// Which operation, from zero.
    pub op: usize,
    /// Its name.
    pub op_name: &'a str,
    /// The move.
    pub segment: &'a Segment,
}

impl Scene {
    /// The scene for a finished run of `setup`, in `job`, generated for
    /// `machine`, by name, where it was for one, with `fixtures`, the setup's
    /// as it was laid out for the run.
    pub fn build(
        job: &Job,
        setup: &Setup,
        machine: Option<&str>,
        (result, fixtures): (&SetupResult, &[PlacedFixture]),
    ) -> Self {
        // Its operations in the order cut, as its results are (decision 0122).
        let cut = result.cut_setup(setup);
        let setup: &Setup = &cut;
        let fixtures = Fixtures::of(fixtures);
        let timed = camcraft_session::checks::timing::motion_of(job, machine);
        let machine = job.machine(machine);
        let stock =
            camcraft_session::checks::chips::Stock::of(job, setup, &result.places, &result.stocks);
        let material = stock.material;
        let mut scene = Self {
            machine: timed.map(|(name, _)| name.to_string()),
            material,
            grained: !stock.grain.is_none(),
            ..Self::default()
        };
        // How each finishing operation meets the grain, as the report reads
        // it: a roughing's walls are cut again.
        let grains: Vec<Option<GrainReading>> = result
            .operations
            .par_iter()
            .enumerate()
            .map(|(i, run)| {
                let spec = setup.operations.get(i)?;
                if spec.strategy.uses().clears {
                    return None;
                }
                camcraft_session::checks::chips::grain_of(run, i, &stock, &result.keyframes)
            })
            .collect();
        // How each finish's travel meets the surfaces it makes, which side it
        // cuts on read there, as the checks read it.
        let surfaces: Vec<Option<SurfaceTravel>> = result
            .operations
            .par_iter()
            .enumerate()
            .map(|(i, run)| {
                camcraft_session::checks::chips::surface_of(run, i, &stock, &result.keyframes)
            })
            .collect();
        for (i, run) in result.operations.iter().enumerate() {
            let tool = setup.operations.get(i).and_then(|spec| job.tool_for(spec));
            let held = setup.operations.get(i).and_then(|spec| {
                camcraft_session::checks::sense::held_over(job, spec, run, &fixtures)
            });
            scene.add_operation(&Made {
                name: &run.name,
                path: &run.path,
                met: run.engagement.as_deref(),
                rpm: run.rpm,
                tool,
                tool_name: setup.operations.get(i).and_then(|o| o.tool.as_deref()),
                machine,
                asked: setup
                    .operations
                    .get(i)
                    .map(|spec| camcraft_session::checks::sense::asked(spec, run.spindle)),
                allowance: run.max_cut_step,
                motion: timed.map(|(_, motion)| motion),
                material,
                fixtures: held.as_ref(),
                bend_limit: camcraft_session::checks::power::bend_limit_of(
                    job,
                    run.resolved.as_ref(),
                ),
                dwell: dwell(run),
                grain: grains.get(i).and_then(Option::as_ref),
                eased: run.grain_eased,
                surface: surfaces.get(i).and_then(Option::as_ref),
                walls: run.detail.walls(),
                ways: run.grain_ways,
            });
        }
        scene.finish();
        scene
    }

    /// Add `made`'s moves after the operations already in it, timed on from
    /// where they end. Its pauses where no move holds it are in its time, as
    /// the run's report counts them, each at the end of the move that reaches
    /// the bottom of its hole, where the tool stands through it.
    pub(crate) fn add_operation(&mut self, made: &Made<'_>) {
        let i = self.ops.len();
        let op = u32::try_from(i).unwrap_or(u32::MAX);
        let first = self.segments.len();
        let mut clock = self.total_time();
        let began = clock;
        // The moves that reach a hole's bottom, by their place in the path,
        // in order, where it pauses there.
        let bottoms = if made.dwell > 0.0 {
            hole_bottoms(made.path)
        } else {
            Vec::new()
        };
        #[allow(clippy::cast_precision_loss)]
        let paused = made.dwell * bottoms.len() as f64;
        let planned = made
            .motion
            .map(|motion| plan(made.path, motion).paused(paused));
        // The chips at the speeds the machine reaches, where the job says
        // how it moves, as the run's report works them out.
        let met = made.met;
        let tool = made.tool.and_then(|t| t.material);
        let chips = met.map(|m| {
            Chips::of(
                made.path,
                m,
                made.rpm,
                planned.as_ref(),
                (made.material, tool),
            )
        });
        let worked = chips.as_ref().and_then(|c| c.as_ref().ok());
        // In a metal, what it asks of the spindle and the tool, as the run's
        // report works it out: none in wood, a board or a plastic.
        let power = Law::of(made.material)
            .zip(made.tool)
            .zip(met)
            .map(|((law, tool), m)| {
                Power::of(
                    made.path,
                    m,
                    made.rpm,
                    planned.as_ref(),
                    (law, Beam::of(tool)),
                )
            });
        let powered = power.as_ref().and_then(|p| p.as_ref().ok());
        for (k, pair) in made.path.moves().windows(2).enumerate() {
            let [from, to] = pair else { continue };
            // Segment `k` ends at move `k + 1`.
            let reached = planned.as_ref().and_then(|p| p.moves().get(k + 1));
            let paused = if bottoms.binary_search(&(k + 1)).is_ok() {
                made.dwell
            } else {
                0.0
            };
            let segment = Segment {
                a: from.to,
                b: to.to,
                kind: to.kind,
                role: to.role,
                op,
                feed: to.feed,
                ends_at: 0.0,
                paused,
                cut: Cut {
                    grain: made.grain.and_then(|g| g.of_move(k + 1)),
                    ..Cut::of(k + 1, met, (worked, powered), reached.map(Reached::fastest))
                },
            };
            clock += match reached {
                Some(m) => m.seconds,
                None if planned.is_some() => 0.0,
                None => duration(segment.length(), to.feed),
            };
            clock += paused;
            self.segments.push(Segment {
                ends_at: clock,
                ..segment
            });
            let r = crate::view::roles::role_index(to.role) as usize;
            if let Some(c) = self.role_counts.get_mut(r) {
                *c += 1;
            }
        }
        cut::removal_rates(self.segments.get_mut(first..).unwrap_or_default(), began);
        // Each move's time, by its place in the path, as the scene has it:
        // moving, its pause left out, as the run's report has it.
        let mut seconds = vec![0.0];
        let mut at = began;
        for s in self.segments.get(first..).unwrap_or_default() {
            seconds.push(s.moving(at));
            at = s.ends_at;
        }
        let sense = met.zip(made.asked.as_ref()).map(|(m, asked)| {
            let mut sense = Sense::of(
                made.path,
                m,
                &seconds,
                planned.as_ref(),
                (asked, made.surface),
            );
            // A lift a fixture forced is not one that could have stayed down,
            // as the checks' CC243 counts them.
            if let Some(held) = made.fixtures {
                sense.kept_off(made.path, &seconds, |a, b| !held.clear(a, b));
            }
            sense
        });
        // The core's own finding, by the core's rule: continuous descents
        // steeper than the plunge ratio, too deep for the allowance. Segment `k`
        // of this operation ends at move `k + 1`.
        let moves = made.path.moves();
        let start = moves.first().map_or(DVec3::ZERO, |m| m.to);
        for d in made.path.steep_descents(start, PLUNGE_RATIO) {
            if d.depth > made.allowance
                && let Some(end) = moves.get(d.last)
            {
                self.steep.push(Steep {
                    index: first + d.last.saturating_sub(1),
                    op: i,
                    drop: d.depth,
                    at: end.to,
                });
            }
        }
        let tool = made.tool;
        let cutter = tool
            .map(|t| cutter_mesh(t, made.machine))
            .unwrap_or_default();
        self.ops.push(OpSpan {
            name: made.name.to_string(),
            tool: made.tool_name.map(str::to_string),
            first,
            count: self.segments.len() - first,
            cutter,
            asked: planned.as_ref().map(Planned::asked_seconds),
            diameter: met.map_or_else(|| tool.map_or(0.0, |t| t.diameter), |m| m.diameter),
            chips: chips.map(|c| c.as_ref().map(OpChips::of).map_err(|e| *e)),
            power: power.map(|p| {
                p.as_ref()
                    .map(|p| OpPower::of(p, made.machine, made.bend_limit))
                    .map_err(|e| *e)
            }),
            sense,
            grain: made.grain.map(|g| g.figures),
            eased: made.eased,
            walls: made.walls,
            ways: made.ways,
        });
    }

    /// What is worked out once its operations are all in: its steep descents
    /// in order, and its moves counted by class.
    pub(crate) fn finish(&mut self) {
        // Once, here, rather than each frame they are listed.
        self.steep.sort_by(|a, b| b.drop.total_cmp(&a.drop));
        self.shade_counts = shading::counts(self);
    }

    /// Estimated machining time for the whole program, in seconds.
    pub fn total_time(&self) -> f64 {
        self.segments.last().map_or(0.0, |s| s.ends_at)
    }

    /// How long the whole program would take at the set feeds, in
    /// seconds, where it is timed on a machine.
    pub fn asked_time(&self) -> Option<f64> {
        self.machine.as_ref()?;
        Some(self.ops.iter().filter_map(|o| o.asked).sum())
    }

    /// What a machining time is, for the hover over it: on the machine,
    /// beside `asked`, its time at the set feeds, where the scene is timed
    /// on one; otherwise an estimate.
    pub fn time_hover(&self, asked: Option<f64>) -> String {
        match (&self.machine, asked) {
            (Some(m), Some(a)) => format!(
                "machining time on machine '{m}', speeding up and slowing down as it \
                 does; {} at the set feeds",
                clock(a)
            ),
            _ => "machining time, estimated".into(),
        }
    }

    /// Where the program stands when `shown` segments are showing, as a replay
    /// position: an operation, and how many of its moves have been made.
    ///
    /// At the end of an operation this is that operation complete, not the next one
    /// unstarted: the material is the same either way, and the operation the
    /// playhead is on is the one to name.
    pub fn position(&self, shown: usize) -> Position {
        match self.at(shown) {
            // A segment is a move after the operation's first, so showing k of an
            // operation's segments means k + 1 of its moves are made.
            Some(at) => {
                let first = self.ops.get(at.op).map_or(0, |o| o.first);
                Position {
                    op: at.op,
                    moves: shown - first + 1,
                }
            }
            None => Position { op: 0, moves: 0 },
        }
    }

    /// Machining time at `p`, in seconds from the start.
    pub fn time_of(&self, p: Playhead) -> f64 {
        let start = p
            .shown
            .checked_sub(1)
            .and_then(|i| self.segments.get(i))
            .map_or(0.0, |s| s.ends_at);
        match self.segments.get(p.shown) {
            Some(s) => start + (s.ends_at - start) * p.fraction,
            None => start,
        }
    }

    /// Estimated machining time for operation `op`, in seconds, if it has
    /// moves: from its first to its last, the tool change before it left out.
    pub fn op_time(&self, op: usize) -> Option<f64> {
        let span = self.ops.get(op).filter(|s| s.count > 0)?;
        Some(
            self.time_of(Playhead::at(span.first + span.count))
                - self.time_of(Playhead::at(span.first)),
        )
    }

    /// Where the program stands after `seconds` of machining.
    pub fn locate(&self, seconds: f64) -> Playhead {
        let shown = self.segments.partition_point(|s| s.ends_at <= seconds);
        let Some(s) = self.segments.get(shown) else {
            return Playhead::at(self.segments.len());
        };
        let start = shown
            .checked_sub(1)
            .and_then(|i| self.segments.get(i))
            .map_or(0.0, |s| s.ends_at);
        let span = s.ends_at - start;
        let fraction = if span > 0.0 {
            ((seconds - start) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        // Numerically at the end is the end: the next segment, not all of this one.
        if fraction >= 1.0 {
            return Playhead::at(shown + 1);
        }
        Playhead { shown, fraction }
    }

    /// `seconds` of machining on from `p`, or back for a negative number, held to
    /// the program.
    pub fn advance(&self, p: Playhead, seconds: f64) -> Playhead {
        let t = (self.time_of(p) + seconds).clamp(0.0, self.total_time());
        if seconds > 0.0 && t >= self.total_time() {
            return Playhead::at(self.segments.len());
        }
        self.locate(t)
    }

    /// How far along segment `p.shown` the tool is at `p`, by its length,
    /// from 0 to 1: as far as its time, but where it pauses at its end, made
    /// in its time less the pause and standing at its end through the rest.
    fn along(&self, p: Playhead) -> f64 {
        let Some(s) = self.segments.get(p.shown).filter(|s| s.paused > 0.0) else {
            return p.fraction;
        };
        let start = p
            .shown
            .checked_sub(1)
            .and_then(|i| self.segments.get(i))
            .map_or(0.0, |s| s.ends_at);
        let (span, moving) = (s.ends_at - start, s.moving(start));
        if moving > 0.0 {
            (p.fraction * span / moving).min(1.0)
        } else {
            1.0
        }
    }

    /// The cutter at `p`: its operation and where its tip is.
    pub fn cutter_at(&self, p: Playhead) -> Option<(usize, DVec3)> {
        match self.segments.get(p.shown) {
            Some(s) => Some((s.op as usize, s.point_at(self.along(p)))),
            None => self.segments.last().map(|s| (s.op as usize, s.b)),
        }
    }

    /// `p` as a replay position, and how far along the move after it: the
    /// whole move where the tool stands at its end.
    pub fn target(&self, p: Playhead) -> (Position, f64) {
        let along = self.along(p);
        if along >= 1.0 {
            return (self.position(p.shown + 1), 0.0);
        }
        if along > 0.0
            && let Some(s) = self.segments.get(p.shown)
        {
            let op = s.op as usize;
            let first = self.ops.get(op).map_or(0, |o| o.first);
            // Segment `k` of an operation joins its moves `k` and `k + 1`: part-way
            // along it, `k + 1` moves are made.
            return (
                Position {
                    op,
                    moves: p.shown - first + 1,
                },
                along,
            );
        }
        (self.position(p.shown), 0.0)
    }

    /// The segment the playhead ends on, when `shown` segments are showing.
    pub fn at(&self, shown: usize) -> Option<AtMove<'_>> {
        let index = shown.checked_sub(1)?;
        let segment = self.segments.get(index)?;
        let op = segment.op as usize;
        let op_name = self.ops.get(op).map_or("", |o| o.name.as_str());
        Some(AtMove {
            op,
            op_name,
            segment,
        })
    }
}

/// How long `run` stands still at the bottom of each hole, in seconds: a
/// drilling's pause, as its program pauses there
/// ([`camcraft_session::checks::chips::paused`] counts them all).
fn dwell(run: &OperationResult) -> f64 {
    match &run.detail {
        StrategyDetail::Drill(r) => r.dwell.filter(|&s| s > 0.0).unwrap_or(0.0),
        _ => 0.0,
    }
}

/// How long a move `length` long takes, in seconds: at its feed, or the
/// assumed rapid rate.
fn duration(length: f64, feed: Option<f64>) -> f64 {
    let rate = feed.filter(|f| *f > 0.0).unwrap_or(ASSUMED_RAPID);
    length / rate * 60.0
}

/// Seconds as `m:ss`, or `h:mm:ss` past an hour.
pub fn clock(seconds: f64) -> String {
    // Whole seconds of a machining program: far inside u64.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let s = seconds.max(0.0).round() as u64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// The twelve edges of a box.
pub fn box_edges(b: &Aabb) -> Vec<(DVec3, DVec3)> {
    let (lo, hi) = (b.min, b.max);
    let corner = |i: u8| {
        DVec3::new(
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z },
        )
    };
    let mut edges = Vec::with_capacity(12);
    for i in 0..8u8 {
        for bit in [1u8, 2, 4] {
            if i & bit == 0 {
                edges.push((corner(i), corner(i | bit)));
            }
        }
    }
    edges
}

/// Segments around the cutter's axis.
const AROUND: u32 = 36;
/// The tool as triangles, the whole of it as the run checks it: its profile
/// revolved about +Z, tip at the origin, up the flutes, neck and shank to what
/// holds it, its own holder or `machine`'s nose, as [`Assembly`] has it.
pub fn cutter_mesh(tool: &ToolSpec, machine: Option<&Machine>) -> Vec<[Vec3; 3]> {
    let assembly = Assembly::of(tool, machine);
    let mut profile: Vec<(f64, f64)> = tip_profile(tool);
    let (radius, end) = profile.last().copied().unwrap_or((0.5, 0.0));
    // A long V-bit's flank can outrun its flutes.
    let flutes = assembly.flutes.max(end);
    profile.push((radius, flutes));
    for piece in &assembly.pieces {
        let bottom = piece.bottom.max(flutes.min(piece.top));
        profile.push((piece.lower_radius, bottom));
        profile.push((piece.upper_radius, piece.top));
    }
    let top = profile.last().map_or(flutes, |p| p.1);
    profile.push((0.0, top));
    let profile: Vec<(f32, f32)> = profile
        .into_iter()
        .map(|(r, z)| (narrow(r), narrow(z)))
        .collect();

    let ring = |(r, z): (f32, f32), k: u32| {
        let a = std::f32::consts::TAU * f32_from(k) / f32_from(AROUND);
        Vec3::new(r * a.cos(), r * a.sin(), z)
    };
    let mut out = Vec::new();
    for pair in profile.windows(2) {
        let [p0, p1] = pair else { continue };
        for k in 0..AROUND {
            let (a0, a1) = (ring(*p0, k), ring(*p0, k + 1));
            let (b0, b1) = (ring(*p1, k), ring(*p1, k + 1));
            // On the axis a quad collapses to one triangle; skip the empty half.
            if p0.0 > 0.0 {
                out.push([a0, a1, b1]);
            }
            if p1.0 > 0.0 {
                out.push([a0, b1, b0]);
            }
        }
    }
    out
}

/// A small count as a float, for angles.
fn f32_from(n: u32) -> f32 {
    // Counts here are tens, far inside f32's exact integer range.
    #[allow(clippy::cast_precision_loss)]
    let f = n as f32;
    f
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::indexing_slicing
)]
mod tests;
