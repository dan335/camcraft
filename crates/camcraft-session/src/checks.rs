//! What must be true before a program is run, checked on the program itself.
//!
//! One list, shared by every front end: the command line prints it when it refuses
//! to post, and the app shows it beside the path. The gate ([`crate::gate`]) is
//! "no failures here", so what the list calls a failure and what refuses to post
//! are the same thing by construction.
//!
//! # Re-derived, not echoed
//!
//! Where it can, a check looks at the path and the part, not at what the strategy
//! or the linker said about their own output. A check that only repeated the
//! producer's opinion would agree with it even when both were wrong. The rapid
//! check drops the job's cutter along every rapid onto the exact mesh; it does not
//! consult the clearance the linker planned with. Only the simulator's verdicts,
//! which need the material as it stood, are reported as the simulator gave them.
//!
//! # Codes
//!
//! `CC1xx` are failures: the program must not be run. `CC2xx` are advisories: look,
//! then decide. The codes are kept stable, so that anything written about them
//! still reads right.

use camcraft_engine::arrange::{Arrangement, Laid, PartLaid};
use camcraft_engine::run::{
    Gouges, Incursion, MeantPart, OperationResult, RunError, StrategyDetail, TabHeld, TabsHeld,
    cutting_tool, gouges,
};
use camcraft_engine::setup::{Bodies, Prepared};
use camcraft_engine::world::World;
use camcraft_geom::timer::Timer;
use camcraft_job::tool_shape::ToolProfile;
use camcraft_job::{Job, Operation, Setup, StockSpec};
use camcraft_sim::stock::{LeftoverPlace, Openings, VerifyReport};
use camcraft_strategy::GroundFaults;
use camcraft_strategy::grain_finish::{GrainFinishReport, Refused};
use camcraft_strategy::lay::LayReport;
use camcraft_strategy::spiral_3d::{Saying, Spiral3dReport};
use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
use camcraft_toolpath::cutter::assembly::Assembly;
use camcraft_toolpath::cutter::dropcutter::{DropCutter, DropTest};
use camcraft_toolpath::fixtures::Fixtures;
use camcraft_toolpath::path::toolpath::{MoveRole, PLUNGE_RATIO, Toolpath};
use glam::DVec3;
use rayon::prelude::*;

mod below_stock;
pub(crate) mod by_tool;
pub mod chips;
mod coolant;
pub(crate) mod fixtures;
pub(crate) mod pins;
mod plunge;
pub mod power;
pub mod scorecard;
pub mod sense;
pub(crate) mod spindle;
pub mod timing;
pub(crate) mod tool_table;
mod unread;
pub(crate) mod workholding;

use self::chips::Worked;
use crate::files::model::quoted;
pub use camcraft_job::say::thousands;
use camcraft_job::say::{Lengths, capitalised, many, times};

/// How serious a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// The program must not be run.
    Fail,
    /// Worth a look before deciding.
    Warn,
    /// For information: expected on many parts.
    Note,
    /// A failure checked for and not found.
    Pass,
}

/// One thing found.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// How serious it is.
    pub level: Level,
    /// Its code, `CC101` and so on.
    pub code: &'static str,
    /// What was found, in a sentence.
    pub message: String,
    /// Supporting numbers, when there are any.
    pub detail: String,
    /// The move it is at, as an index into its operation's path, when it is at one.
    pub at_move: Option<usize>,
}

/// Findings for one operation, or for the whole setup.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// The operation's index, or `None` for the setup as a whole.
    pub op: Option<usize>,
    /// Its name.
    pub title: String,
    /// What was found, failures first.
    pub findings: Vec<Finding>,
}

/// Everything checked for one setup's run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Checks {
    /// The setup first, then each operation in order.
    pub groups: Vec<Group>,
}

impl Checks {
    /// Every failure, with the group it is in.
    pub fn failures(&self) -> impl Iterator<Item = (&Group, &Finding)> {
        self.groups
            .iter()
            .flat_map(|g| g.findings.iter().map(move |f| (g, f)))
            .filter(|(_, f)| f.level == Level::Fail)
    }

    /// Whether nothing failed.
    pub fn passed(&self) -> bool {
        self.failures().next().is_none()
    }

    /// Every failure as a line of text, for a log.
    pub fn failure_lines(&self) -> Vec<String> {
        self.failures().map(|(g, f)| f.line(g)).collect()
    }

    /// `finding` among operation `op`'s own, failures first, or the setup's
    /// where `op` is `None` or has no group, as one left out of the run has
    /// none.
    pub(crate) fn add_to(&mut self, op: Option<usize>, finding: Finding) {
        match self
            .groups
            .iter_mut()
            .find(|g| g.op.is_some() && g.op == op)
        {
            Some(group) => {
                group.findings.push(finding);
                group.findings = sorted(std::mem::take(&mut group.findings));
            }
            None => self.add_to_setup(finding),
        }
    }

    /// `finding` among the setup's own, failures first.
    pub(crate) fn add_to_setup(&mut self, finding: Finding) {
        if let Some(group) = self.groups.iter_mut().find(|g| g.op.is_none()) {
            group.findings.push(finding);
            group.findings = sorted(std::mem::take(&mut group.findings));
        }
    }
}

/// CC116: a setup that starts from what the setups `from` left, by name,
/// fails where any of them, `failed`, did not pass its own checks: it was
/// planned and checked against material a program not to be run would
/// leave, and is not to be run either. It still runs, so it can be looked
/// at and played back.
pub(crate) fn started_from(from: &[String], failed: &[&str]) -> Finding {
    let all = quoted(from.iter().map(String::as_str));
    if failed.is_empty() {
        finding(
            Level::Pass,
            "CC116",
            format!(
                "This setup starts from the stock {all} left, and {} its checks.",
                if from.len() > 1 {
                    "each of those setups passed"
                } else {
                    "that setup passed"
                }
            ),
            String::new(),
        )
    } else {
        finding(
            Level::Fail,
            "CC116",
            format!(
                "This setup starts from the stock {} left, and {} not pass {} checks. Do not \
                 run this program.",
                quoted(failed.iter().copied()),
                if failed.len() > 1 {
                    "those setups did"
                } else {
                    "that setup did"
                },
                if failed.len() > 1 { "their" } else { "its" }
            ),
            format!(
                "This setup is planned and checked on the stock {all} left. Fix the problems \
                 in {} first.",
                quoted(failed.iter().copied())
            ),
        )
    }
}

impl Finding {
    /// It as a line of text, for a log: its code, `group`'s title, what was
    /// found, and its numbers.
    pub fn line(&self, group: &Group) -> String {
        let detail = if self.detail.is_empty() {
            String::new()
        } else {
            format!(" ({})", self.detail)
        };
        format!("{} {}: {}{detail}", self.code, group.title, self.message)
    }

    /// It, at move `i` of its operation's path.
    pub(crate) fn at(self, i: usize) -> Self {
        Self {
            at_move: Some(i),
            ..self
        }
    }
}

/// Check one setup's run.
///
/// `prepared` is the setup as it was laid out, from `bodies`, its models, and
/// `arrangement` where its sheets laid their parts; `setup` is its index in
/// `job`, generated for `machine`, by name, where it was for one;
/// `operations` are what the run made, with what was `worked` out of each, one
/// for each in order ([`Worked::all`]); `verify` is the simulator's verdict on
/// the material, with the places it found left over the part, judged by
/// `verify_budget` below it and `leftover_limit` above it; `model_warnings`
/// are the models' own, reported as they are. The checks that take longest,
/// CC112 among them, are metered on `timer` (decision 0126).
#[allow(clippy::too_many_arguments)]
pub fn check(
    job: &Job,
    setup: usize,
    machine: Option<&str>,
    (prepared, bodies, arrangement): (&Prepared, &Bodies<'_>, &Arrangement),
    (operations, worked): (&[OperationResult], &[Worked]),
    verify: (&VerifyReport, &[LeftoverPlace]),
    (verify_budget, leftover_limit): (f64, f64),
    model_warnings: &[String],
    timer: &Timer,
) -> Checks {
    let (cc111, cc112, cc117) = (
        timer.meter("CC111"),
        timer.meter("CC112"),
        timer.meter("CC117"),
    );
    debug_assert_eq!(operations.len(), worked.len(), "one worked out for each");
    // Every length a finding says is in the job's unit.
    let u = Lengths(job.unit);
    let mut groups = Vec::with_capacity(operations.len() + 1);
    let mut findings = setup_findings(verify, (verify_budget, leftover_limit), model_warnings, u);
    if let Some(s) = job.setups.get(setup) {
        findings.extend(sheet_findings(job, s, arrangement));
    }
    groups.push(Group {
        op: None,
        title: job
            .setups
            .get(setup)
            .map_or_else(|| "setup".to_string(), |s| format!("setup {}", s.name)),
        findings: sorted(findings),
    });
    let ops = job.setups.get(setup).map(|s| &s.operations);
    let cutter = prepared.drop_cutter();
    // The part as the setup's operations mean to leave it, once for them all.
    let meant = MeantPart::of(job, setup, prepared, bodies, operations);
    // The part as each operation meets it, asked of one world for them all.
    let world = World::alone(job, prepared, bodies);
    // The setup's fixtures, once for them all: none where it has none.
    let fixtures = Fixtures::of(&prepared.fixtures);
    // The machine, where the job says how it moves: CC236 and CC237, and the
    // speeds the chips are worked out at.
    let resolution = sense::resolution_of(job, setup, machine);
    // The machine as it is, whether or not it says how it moves: CC118,
    // CC119 and CC250, where it says what its spindle does.
    let spindle = machine.and_then(|name| Some((name, job.spec(name)?)));
    // The metal the setup's stock is, where it is one: CC254.
    let metal = job.setups.get(setup).and_then(|s| job.metal_of(s));
    // The machine where it says how it moves: its name.
    let moving = timing::motion_of(job, machine).map(|(name, _)| name);
    // Where the setup's stock and models stand: CC256.
    let heights = prepared.heights();
    // Only what has paths: an operation left out of the run has nothing to check.
    let per_op: Vec<Group> = operations
        .par_iter()
        .zip(worked)
        .enumerate()
        .filter(|(_, (op, _))| op.made.has_paths())
        .map(|(i, (op, worked))| {
            let spec = ops.and_then(|o| o.get(i));
            // Cut past the part only as asked, as CC112 has it.
            let tool = spec.and_then(|spec| {
                let leave = spec.stock_to_leave();
                let into = Allowance::new(leave.radial.min(0.0), leave.axial.min(0.0)).ok()?;
                EffectiveTool::of(&job.tool_for(spec)?.build().ok()?, into).ok()
            });
            let mut findings = operation_findings(op, tool.as_ref(), &cutter, job.tolerance, u);
            // CC256, where it goes below the stock's bottom unasked: pin
            // holes go into the spoilboard as their pins ask.
            let floor = below_stock::floor(op, &heights);
            let floor = match (spec, &prepared.pins) {
                (Some(s), Some(pins)) if s.locates.is_some() => floor.min(pins.bottom),
                _ => floor,
            };
            findings.extend(below_stock::finding_of(
                &op.path,
                (floor, heights.stock_bottom),
                job.tolerance,
                u,
            ));
            // CC266, what it was given and does not use.
            findings.extend(spec.and_then(unread::finding));
            // CC112, and CC226 where it was to leave stock.
            if let Some(spec) = spec {
                findings.extend(cc112.time(|| part_kept(&world, spec, op, meant.as_ref())));
            }
            // CC111, where it keeps clear of some of the part.
            if let Some(spec) = spec.filter(|s| s.surfaces.avoids_any()) {
                findings.push(cc111.time(|| clearances_kept(&world, spec, op)));
            }
            // CC117, where the setup has fixtures, and CC249, what they made
            // it leave.
            if !fixtures.is_empty() {
                findings.push(cc117.time(|| fixtures::kept(job, spec, op, &fixtures)));
            }
            findings.extend(fixtures::left(op, u));
            if let (Some(name), Some(planned)) = (moving, &worked.planned) {
                findings.extend(timing::findings(name, planned));
            }
            if let Some((name, def)) = spindle {
                findings.extend(spindle::findings(name, def, op));
            }
            // CC120, where its tool says it does not cut at its centre, and
            // CC254, in a metal.
            if let Some(tool) = spec.and_then(|s| job.tool_for(s)) {
                findings.extend(plunge::finding(tool, op, job.tolerance, u));
                if let Some(metal) = metal {
                    findings.extend(coolant::finding(metal, tool, op.coolant));
                }
            }
            // The chips: CC238 where it clears material, CC239, and CC240
            // where the stock gives a grain.
            let clears = spec.is_some_and(|s| s.strategy.uses().clears);
            findings.extend(chips::findings(op, worked, moving, clears, u));
            // CC255, where it asks to use the grain and there is none to use.
            if let (Some(spec), Some(s)) = (spec, job.setups.get(setup)) {
                findings.extend(chips::grain_unused(job, s, spec, op));
            }
            // What cutting a metal asks of the spindle and the tool: CC251 to
            // CC253.
            findings.extend(power::findings(job, spec, op, worked, moving, spindle));
            // Whether the path makes sense: CC241 to CC246; a lift that went
            // over a fixture, its tool held as the moves between cuts are
            // planned, all of each clearance kept, not one that could have
            // stayed down.
            let over_fixtures = spec.and_then(|s| sense::held_over(job, s, op, &fixtures));
            if let Some(spec) = spec
                && let Some(sense) = sense::sense_of(
                    op,
                    spec,
                    worked.planned.as_ref(),
                    (over_fixtures.as_ref(), worked.surface.as_ref()),
                )
            {
                findings.extend(sense::findings(
                    &op.path,
                    &sense::asked(spec, op.spindle),
                    &sense,
                    resolution,
                    u,
                ));
            }
            Group {
                op: Some(i),
                title: format!("{}. {}", i + 1, op.name),
                findings: sorted(findings),
            }
        })
        .collect();
    groups.extend(per_op);
    Checks { groups }
}

/// CC247: the guards, caps and fallbacks of adaptive clearing that changed
/// its path, each with how often and where it was first hit (decision 0066).
/// A note: the path is checked as any other; what it says is where the
/// method fell back on a guard rather than doing what it is decided to.
fn adaptive_guards(r: &camcraft_strategy::adaptive::AdaptiveReport, u: Lengths) -> Option<Finding> {
    let hit: Vec<String> = r
        .guards
        .counts()
        .filter(|(g, n)| g.tells() && *n > 0)
        .map(|(g, n)| match r.guards.first(g) {
            Some(at) => format!("{} ({}, the first at {})", g.says(), times(n), u.xyz(at)),
            None => format!("{} ({})", g.says(), times(n)),
        })
        .collect();
    if hit.is_empty() {
        return None;
    }
    Some(finding(
        Level::Note,
        "CC247",
        "Adaptive clearing could not clear some places in its usual way, and used a \
         fallback there."
            .into(),
        format!(
            "{}. It does this where the shape or the load is one it cannot clear in its usual \
             way. Look at the toolpath there.",
            hit.join("; ")
        ),
    ))
}

/// CC207. Floors picked for a pocket that its tool is too wide for, `n` of
/// them.
fn narrow_floors(n: u64) -> Option<Finding> {
    (n > 0).then(|| {
        finding(
            Level::Warn,
            "CC207",
            format!(
                "{} left, as the tool is too wide for {}.",
                many(n, "picked floor is", "picked floors are"),
                if n == 1 { "it" } else { "them" }
            ),
            "Cut what is left with a smaller tool.".into(),
        )
    })
}

/// CC248: what adaptive clearing could reach and left, worth a pass by the
/// job's tolerance and thicker than the stock it is to leave on the part's
/// sides: each level's, by why it was left, with how wide it is at its widest
/// and a point in it (decision 0066); and, told apart, the pieces it left no
/// thicker than that stock, which a finish takes.
fn adaptive_leftovers(
    r: &camcraft_strategy::adaptive::AdaptiveReport,
    u: Lengths,
) -> Option<Finding> {
    let left: Vec<_> = r.leftovers.iter().filter(|l| l.area > 0.0).collect();
    let (pieces, within) = r
        .leftovers
        .iter()
        .fold((0, 0.0), |(n, a), l| (n + l.within.0, a + l.within.1));
    if left.is_empty() && pieces == 0 {
        return None;
    }
    let area = left.iter().fold(0.0, |a, l| a + l.area);
    let volume = left.iter().fold(0.0, |v, l| v + l.volume);
    // One level's are together, one for each reason.
    let mut on: Vec<f64> = left.iter().map(|l| l.z).collect();
    on.dedup();
    let mut levels: Vec<String> = left
        .iter()
        .map(|l| {
            let room = if l.room.0 > 0.0 {
                format!(
                    ", with room for the tool's center of {}, {} wide and {} long",
                    u.area(l.room.0, 2),
                    u.len(l.room.1, 2),
                    u.len(l.room.2, 2)
                )
            } else {
                String::new()
            };
            format!(
                "{}, {} wide at its widest, at {}: {}{room}",
                u.some_area(l.area, 1),
                u.len(l.width, 2),
                u.xyz(l.at.extend(l.z)),
                l.why.says()
            )
        })
        .collect();
    if pieces > 0 {
        levels.push(format!(
            "and {}, {} in all, no thicker than the stock to leave on the sides, which the \
             finishing pass takes, so not counted",
            many(pieces, "piece", "pieces"),
            u.some_area(within, 2)
        ));
    }
    let message = if left.is_empty() {
        "Adaptive clearing left nothing it could reach thicker than the stock to leave on the \
         sides."
            .to_string()
    } else {
        format!(
            "Adaptive clearing left {} it could reach, on {}, about {} in all.",
            u.some_area(area, 1),
            many(on.len(), "level", "levels"),
            u.some_volume(volume, 0),
        )
    };
    Some(finding(
        Level::Note,
        "CC248",
        message,
        format!("{}.", levels.join("; ")),
    ))
}

/// CC115: a level of adaptive clearing that ended on a bound on its work,
/// its passes, its steps or passes in a row that cut nothing, with how much
/// it left and where: the program was cut short of what it is for, and is
/// not to be run.
fn adaptive_bound(r: &camcraft_strategy::adaptive::AdaptiveReport, u: Lengths) -> Option<Finding> {
    use camcraft_strategy::adaptive::LeftWhy;
    let bound: Vec<_> = r
        .leftovers
        .iter()
        .filter(|l| l.why == LeftWhy::Bound)
        .collect();
    if bound.is_empty() {
        return None;
    }
    let area: f64 = bound.iter().map(|l| l.area + l.within.1).sum();
    let levels: Vec<String> = bound
        .iter()
        .map(|l| {
            format!(
                "{} left at {}",
                u.some_area(l.area + l.within.1, 1),
                u.xyz(l.at.extend(l.z))
            )
        })
        .collect();
    Some(finding(
        Level::Fail,
        "CC115",
        format!(
            "Adaptive clearing stopped early on {} and left {} that the tool could reach. Do \
             not run this program.",
            many(bound.len(), "level", "levels"),
            u.some_area(area, 1)
        ),
        format!(
            "{}. Each level has a limit on its passes, its steps and the passes in a row that \
             cut nothing, and this one reached it. Look at the toolpath there, and report it.",
            levels.join("; ")
        ),
    ))
}

fn sorted(mut findings: Vec<Finding>) -> Vec<Finding> {
    // Stable, so checks of one level keep their code order.
    findings.sort_by_key(|f| f.level);
    findings
}

pub(crate) fn finding(
    level: Level,
    code: &'static str,
    message: String,
    detail: String,
) -> Finding {
    Finding {
        level,
        code,
        message,
        detail,
        at_move: None,
    }
}

/// How many places CC206 says where they are, the largest.
const PLACES_SAID: usize = 4;

/// CC206: material the setup leaves more than `limit` above the part (1 mm,
/// or in a metal a tenth of one or two simulation cells,
/// [`camcraft_engine::run::leftover_limit`]), whoever left it and why, as the simulator finds it: how much and how tall, and,
/// place by place, the largest, each with how much, where and how tall, so a
/// person can find it on the part. A note: a cutter cannot reach everywhere,
/// a round one into a square corner among them, and an operation may be told
/// to leave material, as a facing held back from a side.
fn leftover(
    verify: &VerifyReport,
    places: &[LeftoverPlace],
    limit: f64,
    u: Lengths,
) -> Option<Finding> {
    if verify.leftover == 0 {
        return None;
    }
    let area: f64 = places.iter().map(|p| p.area_mm2).sum();
    let mut said: Vec<String> = places
        .iter()
        .take(PLACES_SAID)
        .map(|p| said_place(p, u))
        .collect();
    if places.len() > PLACES_SAID {
        said.push(format!("and {} smaller", places.len() - PLACES_SAID));
    }
    Some(finding(
        Level::Note,
        "CC206",
        format!(
            "Stock is left more than {} above the part in {}, {} in all and up to {} high.",
            u.trimmed(limit, 2),
            many(places.len(), "place", "places"),
            u.area(area, 1),
            u.len(verify.tallest_leftover_mm, 2)
        ),
        format!(
            "{}. No tool reached there, as a round tool cannot reach into a square inside \
             corner, or an operation was set to leave it.",
            said.join("; ")
        ),
    ))
}

/// CC259: tabs that hold less than half the height asked of them, in the
/// stock as the setup leaves it ([`SetupResult::tabs`]): an operation that
/// cut through one, a drill's hole, or a block cut thinner from the other
/// side, leaves it standing in less stock, or in none, and the part held by
/// nothing. CC260: an outline too short for any tab, which holds its part by
/// nothing ([decision 0120]).
///
/// [`SetupResult::tabs`]: camcraft_engine::run::SetupResult::tabs
/// [decision 0120]: ../../../docs/decisions/0120-tabs-on-the-layout.md
pub(crate) fn tabs_hold(tabs: Option<&TabsHeld>, u: Lengths) -> Vec<Finding> {
    let Some(tabs) = tabs else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let weak: Vec<&TabHeld> = tabs
        .tabs
        .iter()
        .filter(|t| t.held < t.asked / 2.0)
        .collect();
    if let Some(first) = weak.first() {
        // Never below none, nor -0.0 written as "-0.0".
        let standing = |t: &&TabHeld| if t.held > 0.0 { t.held } else { 0.0 };
        let most = weak.iter().map(standing).fold(0.0, f64::max);
        let least = weak.iter().map(standing).fold(f64::INFINITY, f64::min);
        let asked = weak.iter().map(|t| t.asked).fold(0.0, f64::max);
        let held = if most - least < 0.05 {
            format!("{} of stock", u.len(most, 1))
        } else {
            format!("{} of stock or less", u.len(most, 1))
        };
        found.push(finding(
            Level::Warn,
            "CC259",
            format!(
                "{} of the {} tabs {} only {held}, less than half the {} asked for.",
                weak.len(),
                tabs.tabs.len(),
                if weak.len() == 1 { "holds" } else { "hold" },
                u.trimmed(asked, 2)
            ),
            format!(
                "The first is at {}. A tab stands on the lowest stock left where it is when the \
                 setup starts. An operation cut through it, or the stock there is thinner than \
                 the tab is high, so less of it stands. The part may come loose before the cut \
                 ends.",
                u.xy(first.at[0], first.at[1])
            ),
        ));
    }
    if tabs.too_short > 0 {
        found.push(finding(
            Level::Warn,
            "CC260",
            format!(
                "{} too short for a tab, so no tab holds {}.",
                many(tabs.too_short, "outline is", "outlines are"),
                if tabs.too_short == 1 { "it" } else { "them" }
            ),
            "An outline needs to be at least twice the tabs' width round to have one. Make the \
             tabs narrower, or hold what is cut there another way."
                .to_string(),
        ));
    }
    found
}

/// CC258: stock the setup leaves standing where the part has an opening no
/// tool of it fits into (`openings`), more than the leftover limit above the
/// part's bottom: a hole, slot or gap narrower than its narrowest tool
/// ([`camcraft_sim::stock::PartSurface::openings`]). No column of the part is
/// under it, so CC206 cannot see it, and the part is not made as drawn. Said
/// as CC206 says its places: how many, how much in all, how tall, and the
/// largest, each where.
pub(crate) fn opened(
    places: &[LeftoverPlace],
    openings: Option<&Openings>,
    u: Lengths,
) -> Option<Finding> {
    let openings = openings.filter(|_| !places.is_empty())?;
    let area: f64 = places.iter().map(|p| p.area_mm2).sum();
    let tallest = places.iter().map(|p| p.tallest_mm).fold(0.0, f64::max);
    let mut said: Vec<String> = places
        .iter()
        .take(PLACES_SAID)
        .map(|p| said_place(p, u))
        .collect();
    if places.len() > PLACES_SAID {
        said.push(format!("and {} smaller", places.len() - PLACES_SAID));
    }
    Some(finding(
        Level::Warn,
        "CC258",
        format!(
            "Stock is left in {} where the model has a hole, slot or gap narrower than every \
             tool of this setup, {} in all and up to {} high.",
            many(places.len(), "place", "places"),
            u.area(area, 1),
            u.len(tallest, 2)
        ),
        format!(
            "{}. The narrowest tool is {} across and does not fit there, so the part is not \
             cut as it is drawn. Cut the opening with a narrower tool, or make it wider in the \
             model.",
            said.join("; "),
            u.trimmed(2.0 * openings.radius(), 2)
        ),
    ))
}

/// A place stock is left, as CC206 and CC258 say it: how much, where and
/// how tall.
fn said_place(p: &LeftoverPlace, u: Lengths) -> String {
    format!(
        "{} from {} to {}, up to {} high",
        u.area(p.area_mm2, 1),
        u.xy(p.lo.x, p.lo.y),
        u.xy(p.hi.x, p.hi.y),
        u.len(p.tallest_mm, 2)
    )
}

fn setup_findings(
    (verify, places): (&VerifyReport, &[LeftoverPlace]),
    (budget, limit): (f64, f64),
    model_warnings: &[String],
    u: Lengths,
) -> Vec<Finding> {
    let mut out = Vec::new();
    out.push(if verify.gouged == 0 {
        finding(
            Level::Pass,
            "CC107",
            "Nothing cuts into the model.".into(),
            format!(
                "The simulated stock was compared with the model at {}, to within {}.",
                many(verify.compared, "point", "points"),
                u.len(budget, 3)
            ),
        )
    } else {
        finding(
            Level::Fail,
            "CC107",
            format!(
                "The program cuts into the model, up to {} deep.",
                u.len(verify.deepest_gouge_mm, 3)
            ),
            format!(
                "The simulated stock is below the model at {} of the {} compared. Play the \
                 program back to see where, and look at the operations' own problems below.",
                many(verify.gouged, "point", "points"),
                thousands(verify.compared)
            ),
        )
    });
    out.extend(leftover(verify, places, limit, u));
    for w in model_warnings {
        out.push(finding(Level::Warn, "CC299", w.clone(), String::new()));
    }
    out
}

/// What is found of each sheet of `setup`'s layout, as `arrangement` laid
/// it: every part it holds has room on it (CC109) and stands within its
/// thickness (CC110); and the setup machines every part of its layout, or
/// says which it does not (CC225), a sheet's apart.
///
/// Every part of the sheet is checked, not only those the setup machines: a
/// sheet that leaves a part out is not the sheet the job describes, whichever
/// setup cuts it.
fn sheet_findings(job: &Job, setup: &Setup, arrangement: &Arrangement) -> Vec<Finding> {
    let u = Lengths(job.unit);
    let mut out = Vec::new();
    let Some(layout) = job.layout_of(setup) else {
        return out;
    };
    let machined = setup.machined(layout);
    for def in &layout.stocks {
        let StockSpec::Arranged(a) = &def.spec else {
            continue;
        };
        let name = &def.name;
        let parts = match arrangement.sheet(&layout.name, name).map(|s| &s.laid) {
            Some(Laid::Done { parts, .. }) => parts,
            Some(Laid::Waiting(missing)) => {
                out.push(finding(
                    Level::Fail,
                    "CC109",
                    format!("The models could not be laid out on sheet '{name}'."),
                    format!(
                        "It waits for {}.",
                        quoted(missing.iter().map(String::as_str))
                    ),
                ));
                continue;
            }
            Some(Laid::Failed(e)) => {
                out.push(finding(
                    Level::Fail,
                    "CC109",
                    format!("The models cannot be laid out on sheet '{name}'."),
                    e.to_string(),
                ));
                continue;
            }
            None => {
                out.push(finding(
                    Level::Fail,
                    "CC109",
                    format!("The models could not be laid out on sheet '{name}'."),
                    String::new(),
                ));
                continue;
            }
        };

        // CC109: every copy of every part has room on its sheet.
        let mut left_out = false;
        for p in parts {
            let (copies, model) = (p.copies.len(), &p.model);
            let too_large = p.too_large();
            if too_large > 0 {
                let why = match (copies, too_large == copies) {
                    (1, _) => format!("Sheet '{name}' is too small for '{model}'."),
                    (_, true) => format!(
                        "Sheet '{name}' is too small for '{model}', so none of its {copies} \
                         copies is placed."
                    ),
                    (_, false) => format!(
                        "Sheet '{name}' is too small for {too_large} of the {copies} copies of \
                         '{model}'."
                    ),
                };
                let detail = "It does not fit inside the sheet's border, whichever way it is \
                              turned. Use a larger sheet, or a narrower border.";
                out.push(finding(Level::Fail, "CC109", why, detail.into()));
                left_out = true;
            }
            let no_room = p.no_room();
            if no_room > 0 {
                let (why, detail) = if copies == 1 {
                    (
                        format!("Sheet '{name}' has no room left for '{model}'."),
                        "It fits on its own, but not beside the other models. Use a larger \
                         sheet, or put a model on another sheet.",
                    )
                } else {
                    (
                        format!(
                            "Sheet '{name}' has no room left for {no_room} of the {copies} copies \
                             of '{model}'."
                        ),
                        "Each fits on its own, but not beside the other models. Use a larger \
                         sheet, or put fewer copies on it.",
                    )
                };
                out.push(finding(Level::Fail, "CC109", why, detail.into()));
                left_out = true;
            }
        }
        if !left_out {
            let placed: usize = parts.iter().map(PartLaid::placed).sum();
            let message = match parts.as_slice() {
                _ if placed == parts.len() => {
                    format!(
                        "Sheet '{name}' holds {}.",
                        if placed == 1 {
                            "its model".to_string()
                        } else {
                            format!("all {placed} of its models")
                        }
                    )
                }
                [one] => format!(
                    "Sheet '{name}' holds all {placed} copies of '{}'.",
                    one.model
                ),
                _ => format!(
                    "Sheet '{name}' holds all {placed} copies of its {} models.",
                    parts.len()
                ),
            };
            out.push(finding(Level::Pass, "CC109", message, String::new()));
        }

        // CC110: what stands on the sheet is within its thickness, as the
        // seat stands it.
        let (bottom, top) = (a.corner[2], a.corner[2] + a.size[2]);
        let tolerance = job.tolerance;
        let mut outside = false;
        // Every copy of a part reaches as high and as low as the others, as a
        // turn about Z moves neither: one finding for them all.
        for p in parts.iter().filter(|p| p.placed() > 0) {
            let [low, high] = p.heights;
            let (above, below) = (high - top, bottom - low);
            let which = match p.copies.len() {
                1 => format!("Model '{}'", p.model),
                _ => format!("Every copy of '{}'", p.model),
            };
            for (by, side) in [(above, "above"), (below, "below")] {
                if by > tolerance {
                    outside = true;
                    out.push(finding(
                        Level::Fail,
                        "CC110",
                        format!("{which} sticks out {} {side} sheet '{name}'.", u.len(by, 3)),
                        format!(
                            "The sheet is {} thick and the model is {} tall. Use a thicker \
                             sheet, or check which way up the model lies.",
                            u.len(a.size[2], 3),
                            u.len(high - low, 3)
                        ),
                    ));
                }
            }
        }
        if !outside {
            out.push(finding(
                Level::Pass,
                "CC110",
                format!("Every model on sheet '{name}' fits within its thickness."),
                String::new(),
            ));
        }

        // CC225: parts on the sheet this setup leaves alone.
        let unlisted: Vec<&str> = layout
            .sheet_parts(name)
            .map(|p| p.model.as_str())
            .filter(|m| !machined.contains(m))
            .collect();
        if !unlisted.is_empty() {
            out.push(finding(
                Level::Warn,
                "CC225",
                format!(
                    "Sheet '{name}' holds {}, which this setup does not cut or check.",
                    quoted(unlisted.iter().copied())
                ),
                "Another setup cuts them, or none does.".into(),
            ));
        }
    }
    // CC225: the layout's parts on no sheet this setup leaves alone.
    let unlisted: Vec<&str> = layout
        .parts
        .iter()
        .filter(|p| p.sheet.is_none())
        .map(|p| p.model.as_str())
        .filter(|m| !machined.contains(m))
        .collect();
    if !unlisted.is_empty() {
        out.push(finding(
            Level::Warn,
            "CC225",
            format!(
                "Layout '{}' holds {}, which this setup does not cut or check.",
                layout.name,
                quoted(unlisted.iter().copied())
            ),
            "This setup treats them as stock. Another setup cuts them, or none does.".into(),
        ));
    }
    out
}

fn operation_findings(
    op: &OperationResult,
    tool: Option<&EffectiveTool>,
    cutter: &DropCutter<'_>,
    tolerance: f64,
    u: Lengths,
) -> Vec<Finding> {
    let path = &op.path;
    let moves = path.moves();
    let start = moves.first().map_or(DVec3::ZERO, |m| m.to);
    let mut out = Vec::new();

    // CC101: a link is a hole the linker never filled.
    let links: Vec<usize> = moves
        .iter()
        .enumerate()
        .filter(|(_, m)| m.role.is_unplanned())
        .map(|(i, _)| i)
        .collect();
    out.push(match links.first() {
        None => finding(
            Level::Pass,
            "CC101",
            "Every move between cuts is planned.".into(),
            String::new(),
        ),
        Some(&i) => finding(
            Level::Fail,
            "CC101",
            format!(
                "The toolpath has {} with no planned move, so it cannot be run.",
                many(links.len(), "gap between cuts", "gaps between cuts")
            ),
            "This is a fault in camcraft. Generate again, and report it if it stays.".into(),
        )
        .at(i),
    });

    // CC102: the cutter dropped along every rapid, onto the part itself.
    match tool {
        Some(tool) => out.push(rapids_through_part(
            path,
            start,
            tool,
            cutter,
            (tolerance, u),
        )),
        None => out.push(finding(
            Level::Fail,
            "CC102",
            "The operation's tool could not be made, so its rapid moves cannot be checked.".into(),
            "Check the tool's sizes in the tool library.".into(),
        )),
    }

    // CC103: going in and coming out are straight down and straight up. Sideways,
    // the cutter drags through the wall it has just cut.
    let mut sideways = Vec::new();
    let mut at = start;
    for (i, m) in moves.iter().enumerate() {
        if matches!(m.role, MoveRole::Plunge | MoveRole::Retract)
            && (m.to.truncate() - at.truncate()).length() > 1e-6
        {
            sideways.push(i);
        }
        at = m.to;
    }
    out.push(match sideways.first() {
        None => finding(
            Level::Pass,
            "CC103",
            "Every plunge goes straight down and every lift straight up.".into(),
            String::new(),
        ),
        Some(&i) => finding(
            Level::Fail,
            "CC103",
            format!(
                "{} sideways.",
                many(
                    sideways.len(),
                    "plunge or lift moves",
                    "plunges or lifts move"
                )
            ),
            "Moving sideways on the way in or out drags the tool through the wall it has just \
             cut. This is a fault in camcraft. Report it."
                .into(),
        )
        .at(i),
    });

    // CC104: every move that feeds has a feed, and no rapid carries one.
    let bad_feed: Vec<usize> = moves
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            let feeds = m.feed.is_some_and(|f| f.is_finite() && f > 0.0);
            if m.role == MoveRole::Rapid {
                m.feed.is_some()
            } else {
                !feeds
            }
        })
        .map(|(i, _)| i)
        .collect();
    out.push(match bad_feed.first() {
        None => finding(
            Level::Pass,
            "CC104",
            "Every cutting move has a feed rate, and no rapid move has one.".into(),
            String::new(),
        ),
        Some(&i) => finding(
            Level::Fail,
            "CC104",
            format!(
                "{} the wrong kind of feed.",
                many(bad_feed.len(), "move has", "moves have")
            ),
            "A cutting move has no feed rate, or a rapid move has one. Check the operation's \
             feeds."
                .into(),
        )
        .at(i),
    });

    // CC105: a plunge at cutting feed, measured as one continuous descent.
    let allowance = op.max_cut_step;
    let deepest = path
        .steep_descents(start, PLUNGE_RATIO)
        .into_iter()
        .filter(|d| d.depth > allowance)
        .max_by(|a, b| a.depth.total_cmp(&b.depth));
    out.push(match deepest {
        None => finding(
            Level::Pass,
            "CC105",
            format!(
                "No cutting move plunges deeper than {} at once.",
                u.len(allowance, 2)
            ),
            String::new(),
        ),
        Some(d) => finding(
            Level::Fail,
            "CC105",
            format!(
                "A cutting move plunges {} down at once, more than the {} the tool may take.",
                u.len(d.depth, 2),
                u.len(allowance, 2)
            ),
            "Plunging that deep at cutting feed can break the tool. Use a ramp or helix \
             entry, or a smaller stepdown."
                .into(),
        )
        .at(d.last),
    });

    // CC106: the simulator's own verdict, which needs the stock as it
    // stood; and the program's first and last moves, gone across from and to
    // anywhere at their height, no lower than the highest of it.
    out.push(rapids_kept_out(op, tolerance, u));

    // CC108: the rest of the tool, its shank and its holder or the spindle's
    // nose, against the material as it stood ([decision 0021]).
    let held = op.assembly.as_ref().is_some_and(Assembly::is_held);
    let (what, were) = if held {
        ("shank and holder", "were")
    } else {
        ("shank", "was")
    };
    let deepest = op
        .contacts
        .iter()
        .max_by(|a, b| a.depth.total_cmp(&b.depth));
    out.push(match (deepest, op.contacts.first()) {
        (Some(c), Some(first)) => {
            let needs = op
                .stickout_needed()
                .zip(op.assembly.as_ref())
                .map(|(needed, a)| {
                    format!(
                        ". The tool needs to stick out {} from the holder, not {}. Set it to \
                         stick out further, or use a longer tool",
                        u.len(needed, 1),
                        u.len(a.stickout, 1)
                    )
                })
                .unwrap_or_default();
            finding(
                Level::Fail,
                "CC108",
                format!(
                    "The tool's {} hits the stock on {}.",
                    c.piece.name(),
                    many(op.contacts.len(), "move", "moves")
                ),
                format!("Up to {} deep{needs}.", u.len(c.depth, 2)),
            )
            .at(first.at)
        }
        _ => finding(
            Level::Pass,
            "CC108",
            format!(
                "The tool's {what} {} clear of the stock.",
                if held { "stay" } else { "stays" }
            ),
            String::new(),
        ),
    });
    // CC216: what that was checked with that the tool does not say.
    if let Some(a) = op.assembly.as_ref().filter(|a| !a.assumed.is_empty()) {
        out.push(finding(
            Level::Note,
            "CC216",
            format!(
                "The tool's {what} {were} checked with a guessed {}.",
                match a.assumed.split_last() {
                    Some((last, rest)) if !rest.is_empty() =>
                        format!("{} and {last}", rest.join(", ")),
                    _ => a.assumed.join(", "),
                }
            ),
            "For a surer check, enter the real sizes in the tool library.".into(),
        ));
    }
    // CC217: nothing holding the tool to check.
    if op.assembly.is_some() && !held {
        out.push(finding(
            Level::Note,
            "CC217",
            "Only the tool's shank was checked against the stock, not what holds it.".into(),
            "To check that too, give the tool a holder in the tool library, or give the machine \
             a spindle nose."
                .into(),
        ));
    }

    // Advisories.
    match &op.detail {
        StrategyDetail::Parallel(r) => sampling(r, &mut out),
        StrategyDetail::Scallop(r) => {
            sampling(&r.sweep, &mut out);
            finished(r.passes, NOTHING_IN_SLOPES, &mut out);
            coarsened(r.coarsened, r.pitch, u, &mut out);
            ground_faults(&r.faults, &mut out);
            if r.unreached > 0 {
                out.push(finding(
                    Level::Warn,
                    "CC212",
                    format!(
                        "{} could not be reached from the edge of the area, so {} not finished.",
                        many(r.unreached, "point", "points"),
                        if r.unreached == 1 {
                            "it is"
                        } else {
                            "they are"
                        }
                    ),
                    String::new(),
                ));
            }
        }
        StrategyDetail::Contour(r) => {
            finished(r.passes, NO_WALL, &mut out);
            if r.unpulled > 0 {
                out.push(finding(
                    Level::Note,
                    "CC215",
                    format!(
                        "{} of the contour could not be pulled onto the model.",
                        many(r.unpulled, "point", "points")
                    ),
                    "They are left where the tool's reach put them, clear of the model and \
                     within the tolerance."
                        .into(),
                ));
            }
        }
        StrategyDetail::Ramp(r) => {
            finished(r.passes, NO_WALL, &mut out);
            if r.unpulled > 0 {
                out.push(finding(
                    Level::Note,
                    "CC215",
                    format!(
                        "{} of the ramp could not be pulled onto the model.",
                        many(r.unpulled, "point", "points")
                    ),
                    "They are left on the ring they came from, clear of the model.".into(),
                ));
            }
        }
        StrategyDetail::Pencil(r) => {
            sampling(&r.sweep, &mut out);
            finished(
                r.passes,
                "There is no inside corner within the boundary at the angle set.",
                &mut out,
            );
            coarsened(r.coarsened, r.pitch, u, &mut out);
        }
        StrategyDetail::Spiral3d(r) => {
            sampling(&r.sweep, &mut out);
            finished(r.passes, NOTHING_IN_BOUNDARY, &mut out);
            coarsened(r.coarsened, r.pitch, u, &mut out);
            ground_faults(&r.faults, &mut out);
            spiral_3d(op, r, None, u, &mut out);
        }
        StrategyDetail::GrainFinish(r) => grain_finish(op, r, u, &mut out),
        StrategyDetail::Flat(r) => finished(
            r.passes,
            if r.flats == 0 {
                "The model has no flat face between the Top and the Bottom."
            } else {
                "No flat face within the boundary has room for the tool."
            },
            &mut out,
        ),
        StrategyDetail::Project(r) => {
            sampling(&r.sweep, &mut out);
            finished(
                r.passes,
                "None of the picked curves passes over the model within the boundary and the \
                 slopes set.",
                &mut out,
            );
        }
        StrategyDetail::Morph(r) => {
            sampling(&r.cut.sweep, &mut out);
            finished(
                r.cut.passes,
                "No pass between the picked curves passes over the model within the boundary and \
                 the slopes set.",
                &mut out,
            );
        }
        StrategyDetail::Spiral(r) | StrategyDetail::Radial(r) => {
            sampling(&r.sweep, &mut out);
            finished(r.passes, NOTHING_IN_SLOPES, &mut out);
        }
        StrategyDetail::MorphedSpiral(r) => {
            sampling(&r.cut.sweep, &mut out);
            finished(r.cut.passes, NOTHING_IN_SLOPES, &mut out);
            coarsened(r.pattern.coarsened, 0.0, u, &mut out);
            if r.pattern.uneven() {
                out.push(finding(
                    Level::Warn,
                    "CC213",
                    format!(
                        "The spiral's turns are up to {} apart, more than the stepover.",
                        u.len(r.pattern.widest, 3)
                    ),
                    "The boundary is too far from its center in places for one spiral to \
                     cover evenly. A rounder boundary, or two operations, would."
                        .into(),
                ));
            }
            if r.pattern.in_rings > 0 {
                out.push(finding(
                    Level::Note,
                    "CC214",
                    format!(
                        "{} of the spiral {} cut in rings instead.",
                        many(r.pattern.in_rings, "piece", "pieces"),
                        if r.pattern.in_rings == 1 { "is" } else { "are" }
                    ),
                    "The boundary curves in too much there for one spiral from its edge to its \
                     center."
                        .into(),
                ));
            }
        }
        StrategyDetail::PocketClearing(r) => {
            if r.rings == 0 {
                out.push(nothing_to_clear());
            }
        }
        StrategyDetail::Chamfer2d(r) => {
            if r.lifted > 0 {
                out.push(finding(
                    Level::Warn,
                    "CC221",
                    format!(
                        "The chamfer is lifted in {} to keep its clearance, so it is narrower \
                         there.",
                        many(r.lifted, "place", "places")
                    ),
                    "A smaller chamfer clearance, or a smaller tool, would cut it full width."
                        .into(),
                ));
            }
            if r.left_out > 0 {
                out.push(finding(
                    Level::Warn,
                    "CC221",
                    format!(
                        "The chamfer is left out in {} where the tool has no room beside the \
                         model.",
                        many(r.left_out, "place", "places")
                    ),
                    "A smaller chamfer clearance, or a smaller tool, would cut more of it.".into(),
                ));
            }
        }
        StrategyDetail::Engrave(r) => {
            if let Some(([x, y], deep)) = r.into_part {
                out.push(finding(
                    Level::Warn,
                    "CC223",
                    format!(
                        "The engraving cuts {} into the model at {}.",
                        u.len(deep, 3),
                        u.xy(x, y)
                    ),
                    "The shape is sunk less deep in the model than the V-bit goes, or is not \
                     sunk there at all. Sink it deeper in the model, or engrave less deep."
                        .into(),
                ));
            }
        }
        StrategyDetail::Adaptive(r) | StrategyDetail::Adaptive2d(r) => {
            if r.passes == 0 {
                out.push(nothing_to_clear());
            }
            if r.no_room > 0 {
                out.push(finding(
                    Level::Warn,
                    "CC208",
                    format!(
                        "{} left uncut, as there is no room to go down into {}.",
                        many(r.no_room, "area is", "areas are"),
                        if r.no_room == 1 { "it" } else { "them" }
                    ),
                    "A smaller helix, or a smaller tool, would reach them.".into(),
                ));
            }
            out.extend(narrow_floors(r.narrow_floors));
            out.extend(adaptive_bound(r, u));
            out.extend(adaptive_guards(r, u));
            out.extend(adaptive_leftovers(r, u));
        }
        StrategyDetail::Profile(r) | StrategyDetail::Pocket(r) | StrategyDetail::Face(r) => {
            if r.too_shallow > 0 {
                out.push(finding(
                    Level::Warn,
                    "CC207",
                    format!(
                        "{} not cut, as the Bottom is not below the Top there.",
                        many(r.too_shallow, "area is", "areas are")
                    ),
                    "Set the Bottom lower, or the Top higher.".into(),
                ));
            }
            out.extend(narrow_floors(r.narrow_floors));
        }
        // A hole the tool does not fit is among the run's own warnings.
        StrategyDetail::Drill(_) => {}
        StrategyDetail::Bore(r) | StrategyDetail::Circular(r) => {
            if r.dropped > 0 {
                out.push(finding(
                    Level::Note,
                    "CC222",
                    format!(
                        "{} left out, as {} would go past the middle of the hole.",
                        many(r.dropped, "pass is", "passes are"),
                        if r.dropped == 1 { "it" } else { "they" }
                    ),
                    "Fewer stepovers, or narrower ones, would keep them.".into(),
                ));
            }
            if r.cores > 0 {
                out.push(finding(
                    Level::Warn,
                    "CC218",
                    format!(
                        "{} left with a core standing in the middle.",
                        many(r.cores, "hole is", "holes are")
                    ),
                    format!(
                        "The core is up to {} across. More stepovers, or wider ones, would cut \
                         it. In a hole that goes right through, the core comes loose.",
                        u.len(r.widest_core, 2)
                    ),
                ));
            }
        }
        StrategyDetail::Thread(r) => {
            // The lead in continues the helix below the hole's bottom, into a
            // blind hole's floor where the thread runs to it.
            if let Some(([x, y], deep)) = r.below_floor {
                out.push(finding(
                    Level::Warn,
                    "CC224",
                    format!(
                        "The thread's lead-in goes {} below the bottom of the hole at {}.",
                        u.len(deep, 3),
                        u.xy(x, y)
                    ),
                    "The lead-in carries the thread on below the hole's bottom. Set the Bottom \
                     that much higher, or make the leads level."
                        .into(),
                ));
            }
        }
        StrategyDetail::Slot(r) => {
            // A slot cuts the middle only, the walls left for a finish.
            if r.narrower > 0 {
                out.push(finding(
                    Level::Note,
                    "CC219",
                    format!(
                        "{} wider than the tool, so the walls are left uncut.",
                        many(r.narrower, "slot is", "slots are")
                    ),
                    format!(
                        "Up to {} is left on each wall. Finish the walls with a 2D contour, or \
                         use a tool as wide as the slot.",
                        u.len(r.most_left, 2)
                    ),
                ));
            }
        }
        StrategyDetail::Trace(r) => {
            if r.steep > 0 {
                out.push(finding(
                    Level::Note,
                    "CC220",
                    format!(
                        "{} of the trace steeper than its maximum angle {} left out.",
                        many(r.steep, "stretch", "stretches"),
                        if r.steep == 1 { "is" } else { "are" }
                    ),
                    "Raise the maximum angle to follow them.".into(),
                ));
            }
        }
    }
    if op.links.suspicious_plunges > 0 {
        out.push(finding(
            Level::Warn,
            "CC202",
            format!(
                "{} above the surface.",
                many(
                    op.links.suspicious_plunges,
                    "plunge does not start",
                    "plunges do not start"
                )
            ),
            "A plunge should start clear of the stock. Play the program back to look at it.".into(),
        ));
    }
    out
}

/// CC106. No rapid goes through the stock, as the simulator found cutting
/// the path into it as it stood before the operation; and the program's
/// first move and its last are no lower than the highest it stood to
/// ([`OperationResult::stood_z`]), less the `tolerance`. Before the first and
/// after the last, the tool goes across from or to wherever the machine is,
/// at their height, over stock nothing has cut, as CC117 holds them over the
/// fixtures.
fn rapids_kept_out(op: &OperationResult, tolerance: f64, u: Lengths) -> Finding {
    let moves = op.path.moves();
    let last = moves.len().saturating_sub(1);
    let ends: &[usize] = if last == 0 { &[0] } else { &[0, last] };
    let low: Vec<(usize, f64)> = op.stood_z.map_or_else(Vec::new, |top| {
        ends.iter()
            .filter_map(|&i| Some((i, moves.get(i)?.to.z)))
            .filter(|&(_, z)| z < top - tolerance)
            .collect()
    });
    let contacts = op.sim.rapid_contacts;
    let (Some(top), Some(&(at, z))) = (op.stood_z, low.first()) else {
        return if contacts == 0 {
            let over = op.stood_z.and_then(|top| {
                let z = ends
                    .iter()
                    .filter_map(|&i| moves.get(i).map(|m| m.to.z))
                    .reduce(f64::min)?;
                Some(format!(
                    "The program starts and ends at Z{} or higher, above the top of the stock at \
                     Z{}.",
                    u.number(z, 3),
                    u.number(top, 3)
                ))
            });
            finding(
                Level::Pass,
                "CC106",
                "No rapid move touches the stock.".into(),
                over.unwrap_or_default(),
            )
        } else {
            finding(
                Level::Fail,
                "CC106",
                format!(
                    "{} through the stock.",
                    many(contacts, "rapid move goes", "rapid moves go")
                ),
                format!(
                    "Up to {} deep. Raise the operation's heights, or play the program back to \
                     see where.",
                    u.len(op.sim.deepest_rapid_contact_mm, 2)
                ),
            )
        };
    };
    let deepest = low
        .iter()
        .map(|&(_, z)| top - z)
        .fold(op.sim.deepest_rapid_contact_mm, f64::max);
    let how = match (low.len(), at) {
        (2, _) => "starts and ends",
        (_, 0) if last > 0 => "starts",
        (_, 0) => "starts and ends",
        _ => "ends",
    };
    let and = if contacts > 0 {
        format!(
            " Also, {} through the stock.",
            many(contacts, "rapid move goes", "rapid moves go")
        )
    } else {
        String::new()
    };
    finding(
        Level::Fail,
        "CC106",
        format!(
            "The program {how} at Z{}, below the top of the stock at Z{}, so the machine would \
             move through the stock to get there.{and}",
            u.number(z, 3),
            u.number(top, 3)
        ),
        format!(
            "Up to {} into the stock. Raise the operation's heights.",
            u.len(deepest, 2)
        ),
    )
    .at(at)
}

/// CC102. The cutter, lowered onto the part at points along each rapid, must sit
/// at or below the rapid: `tool` is the operation's, smaller by what a negative
/// stock to leave cuts past the part, beside which a rapid goes down and up.
///
/// Points are spaced `2 * sqrt(2 R t)` apart for a cutter of radius `R` and a
/// tolerance `t`. The cutter's discs at neighbouring points then overlap so that
/// what lies between them, at the edge of the swept band, is no wider than `t`: a
/// feature must be narrower than the tolerance to be missed.
fn rapids_through_part(
    path: &Toolpath,
    start: DVec3,
    tool: &EffectiveTool,
    cutter: &DropCutter<'_>,
    (tolerance, u): (f64, Lengths),
) -> Finding {
    let r = tool.max_radius();
    let spacing = if r > tolerance {
        2.0 * (2.0 * r * tolerance).sqrt()
    } else {
        tolerance
    }
    .max(1e-3);
    let mut hits = 0u64;
    let mut deepest = 0.0_f64;
    let mut first = None;
    let mut at = start;
    for (i, m) in path.moves().iter().enumerate() {
        if m.role == MoveRole::Rapid {
            let over = rapid_depth(at, m.to, tool, cutter, spacing);
            if over > 1e-3 {
                hits += 1;
                deepest = deepest.max(over);
                first.get_or_insert(i);
            }
        }
        at = m.to;
    }
    if hits == 0 {
        finding(
            Level::Pass,
            "CC102",
            "No rapid move goes through the model.".into(),
            format!(
                "The ⌀{} tool was checked every {} along each rapid move.",
                u.len(2.0 * r, 2),
                u.len(spacing, 2)
            ),
        )
    } else {
        Finding {
            at_move: first,
            ..finding(
                Level::Fail,
                "CC102",
                format!(
                    "{} through the model.",
                    many(hits, "rapid move goes", "rapid moves go")
                ),
                format!(
                    "Up to {} deep. Raise the operation's heights, or play the program back to \
                     see where.",
                    u.len(deepest, 2)
                ),
            )
        }
    }
}

/// How far the part stands above the cutter anywhere along one rapid.
fn rapid_depth(
    a: DVec3,
    b: DVec3,
    tool: &impl DropTest,
    cutter: &DropCutter<'_>,
    spacing: f64,
) -> f64 {
    let length = (b.truncate() - a.truncate()).length();
    let steps = (length / spacing).ceil().clamp(1.0, 1.0e6);
    // Clamped, so the narrowing is exact.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = steps as u32;
    (0..=steps)
        .filter_map(|k| {
            let p = a.lerp(b, f64::from(k) / f64::from(steps));
            cutter.drop_at(tool, p.x, p.y).map(|z| z - p.z)
        })
        .fold(0.0, f64::max)
}

/// CC111. The tool, dropped at points along every move that feeds onto the
/// faces operation `spec` avoids, each grown by its clearance and the
/// operation's stock to leave, must rest no higher than the move but for
/// the tolerance: higher, the tool is inside the clearance, rubbing or
/// cutting what it was to keep clear of.
///
/// Re-derived, as CC102 is: the faces found again from the job on the models
/// `prepared` was laid out from, and the program as it is posted, after
/// linking, arc fitting and feed changes, every lead, ramp and link along
/// with the cuts. The tolerance is the job's and smoothing's together, which
/// the program follows the part within. Points are spaced as CC102 spaces
/// them, along arcs as they turn.
fn clearances_kept(world: &World<'_>, spec: &Operation, op: &OperationResult) -> Finding {
    let job = world.job();
    let cannot = |why: String| {
        finding(
            Level::Fail,
            "CC111",
            "The faces this operation keeps clear of could not be found again, so it cannot be \
             checked against them."
                .into(),
            why,
        )
    };
    let surfaces = match world.part(&spec.surfaces, &spec.name) {
        Ok(surfaces) => surfaces,
        Err(e) => return cannot(e.to_string()),
    };
    let seat = match cutting_tool(job, spec).and_then(|t| Ok(world.drop(&surfaces, &t)?)) {
        Ok(seat) => seat,
        Err(e) => return cannot(e.to_string()),
    };
    // What it was held to, as its run resolved it.
    let Some(slack) = op
        .resolved
        .as_ref()
        .map(|r| r.total_tolerance(job.tolerance))
    else {
        return cannot("It was not run with a tool.".into());
    };
    let u = Lengths(job.unit);
    let r = seat.tool().max_radius();
    let spacing = if r > slack {
        2.0 * (2.0 * r * slack).sqrt()
    } else {
        slack
    }
    .max(1e-3);
    let moves = op.path.moves();
    let mut at = moves.first().map_or(DVec3::ZERO, |m| m.to);
    let mut hits = 0u64;
    let mut deepest = 0.0_f64;
    let mut first = None;
    for (i, m) in moves.iter().enumerate() {
        if m.role != MoveRole::Rapid {
            let steps = (m.length(at) / spacing).ceil().clamp(1.0, 1.0e6);
            // Clamped, so the narrowing is exact.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let steps = steps as u32;
            let into = (0..=steps)
                .map(|k| seat.into_avoided(m.point_at(at, f64::from(k) / f64::from(steps)), slack))
                .fold(0.0, f64::max);
            if into > 0.0 {
                hits += 1;
                deepest = deepest.max(into);
                first.get_or_insert(i);
            }
        }
        at = m.to;
    }
    if hits == 0 {
        finding(
            Level::Pass,
            "CC111",
            "The tool keeps clear of every face it is to keep clear of.".into(),
            format!(
                "The ⌀{} tool was checked every {} along each move.",
                u.len(2.0 * r, 2),
                u.len(spacing, 2)
            ),
        )
    } else {
        Finding {
            at_move: first,
            ..finding(
                Level::Fail,
                "CC111",
                format!(
                    "The tool comes too close to a face it is to keep clear of, on {}.",
                    many(hits, "move", "moves")
                ),
                format!(
                    "It comes up to {} inside the clearance. Play the program back to see where.",
                    u.len(deepest, 3)
                ),
            )
        }
    }
}

/// CC112 and CC226. The cutting tool, shrunk all round by the tolerance and
/// the smoothing tolerance, dropped onto the part as the setup's operations
/// mean to leave it along every move the program feeds on, must rest no
/// higher than the move ([`gouges`]): higher, the tool is cut into the part,
/// and the program fails (CC112). With the operation's stock to leave and
/// its groups' own as well, higher is a cut into what it was to leave, which
/// is said (CC226).
///
/// Re-derived, as CC102 and CC111 are, from the job, the models and the
/// program as it is posted; and asked of the part itself, with no grid
/// between, so how fine the material is simulated changes nothing.
fn part_kept(
    world: &World<'_>,
    spec: &Operation,
    op: &OperationResult,
    meant: Result<&MeantPart<'_>, &RunError>,
) -> Vec<Finding> {
    let job = world.job();
    let cannot = |why: String| {
        vec![finding(
            Level::Fail,
            "CC112",
            "The model could not be prepared for checking, so this operation cannot be checked \
             against it."
                .into(),
            why,
        )]
    };
    let meant = match meant {
        Ok(meant) => meant,
        Err(e) => return cannot(e.to_string()),
    };
    let found = match gouges(world, spec, op, meant) {
        Ok(found) => found,
        Err(e) => return cannot(e.to_string()),
    };
    let Gouges {
        into_part,
        into_left,
        slack,
    } = found;
    let mut out = Vec::new();
    let u = Lengths(job.unit);
    let r = job.tool_for(spec).map_or(0.0, |t| t.diameter / 2.0);
    out.push(if into_part.found() {
        let mut detail = incursion_detail(&into_part, slack, u);
        if let Some(why) = wider_than_a_hole(op, r, job.tolerance) {
            detail = format!("{why} {detail}");
        }
        located(
            finding(
                Level::Fail,
                "CC112",
                format!(
                    "The tool cuts into the model on {}.",
                    many(into_part.moves, "move", "moves")
                ),
                detail,
            ),
            &into_part,
        )
    } else {
        finding(
            Level::Pass,
            "CC112",
            "The tool stays out of the model.".into(),
            format!(
                "The ⌀{} tool was checked along each move, to within {}.",
                u.len(2.0 * r, 2),
                u.len(slack, 3)
            ),
        )
    });
    if let Some(left) = into_left.filter(Incursion::found) {
        out.push(located(
            finding(
                Level::Warn,
                "CC226",
                format!(
                    "The tool cuts into the stock it was to leave on the model, on {}.",
                    many(left.moves, "move", "moves")
                ),
                incursion_detail(&left, slack, u),
            ),
            &left,
        ));
    }
    out
}

/// How deep and where an incursion went, against `slack`: how far into the
/// part the shortest way out, sideways or up, and how much higher it would
/// have to be to clear it straight up, which beside a wall is the wall's
/// height however little the tool is into it.
fn incursion_detail(i: &Incursion, slack: f64, u: Lengths) -> String {
    let at = i.first.map_or(String::new(), |(_, p)| {
        format!(" The first is at {}.", u.xyz(p))
    });
    format!(
        "It goes up to {} too deep, past the {} tolerance, and would have to be {} higher to \
         clear it.{at}",
        u.len(i.all_round, 3),
        u.len(slack, 3),
        u.len(i.deepest, 3)
    )
}

/// `f` at the first move `i` went in on.
fn located(f: Finding, i: &Incursion) -> Finding {
    match i.first {
        Some((at, _)) => f.at(at),
        None => f,
    }
}

/// Why a drilling operation cut into the part, where its tool, `radius`
/// across, is wider than a hole it drilled by more than `tolerance`.
fn wider_than_a_hole(op: &OperationResult, radius: f64, tolerance: f64) -> Option<&'static str> {
    let StrategyDetail::Drill(r) = &op.detail else {
        return None;
    };
    r.holes
        .iter()
        .any(|h| radius - h.radius > tolerance)
        .then_some("The tool is wider than the hole.")
}

/// Roughing that found nothing to clear.
fn nothing_to_clear() -> Finding {
    finding(
        Level::Warn,
        "CC205",
        "This operation found nothing to clear.".into(),
        "The stock may already be below its Top. Check its Top and Bottom.".into(),
    )
}

/// Why a finishing pass over a pattern may find nothing: none of it within the
/// boundary and the slopes.
const NOTHING_IN_SLOPES: &str = "No part of the model lies within the boundary and the slopes set.";

/// Why a finishing pass over a pattern may find nothing: none of it within the
/// boundary.
const NOTHING_IN_BOUNDARY: &str = "No part of the model lies within the boundary.";

/// Why a finishing pass round walls may find nothing.
const NO_WALL: &str = "No wall lies within the boundary, the heights and the slopes set.";

/// A finishing pass that cut nothing, and `why`.
fn finished(passes: u64, why: &str, out: &mut Vec<Finding>) {
    if passes == 0 {
        out.push(finding(
            Level::Warn,
            "CC209",
            "This operation found nothing to finish.".into(),
            why.into(),
        ));
    }
}

/// A field's grid coarsened to stay within its budget, to `pitch` if known.
fn coarsened(coarsened: bool, pitch: f64, u: Lengths, out: &mut Vec<Finding>) {
    if coarsened {
        out.push(finding(
            Level::Warn,
            "CC210",
            if pitch > 0.0 {
                format!(
                    "This operation worked on a coarser grid, {}, to keep within its memory \
                     limit.",
                    u.len(pitch, 3)
                )
            } else {
                "This operation worked on a coarser grid, to keep within its memory limit.".into()
            },
            "Its passes are placed less exactly. Give it a smaller boundary.".into(),
        ));
    }
}

/// What went wrong building the surface of places the tool's tip can be and
/// cutting the ground a finish runs over from it: prisms left out, a hole in
/// it (CC232); places where the ground ends found only to the bound of their
/// search (CC233).
fn ground_faults(f: &GroundFaults, out: &mut Vec<Finding>) {
    if let Some((summary, detail)) = f.left_out() {
        out.push(finding(Level::Warn, "CC232", summary, detail));
    }
    if f.halvings_bounded > 0 {
        out.push(finding(
            Level::Note,
            "CC233",
            format!(
                "In {}, the edge of the ground to finish was found only roughly.",
                many(f.halvings_bounded, "place", "places")
            ),
            "The tool may stop a little short of where the surface changes there.".into(),
        ));
    }
}

/// What each of a 3D spiral's spirals found that is not the one even spiral
/// it was asked for: sharp turns where it crosses an edge of the part
/// (CC227), at the sharpest's move; turns farther apart than the stepover
/// (CC228); pieces of its turns left off it (CC229) and its going back round
/// its middle (CC231), each at the move nearest the first and saying where
/// that is; the pieces the check of its moves broke it into (CC230); and its
/// flips to Delaunay stopped at their bound (CC235). Where the operation has
/// more than one spiral, each finding says which: "spiral k of n", after
/// `whose`, the steep ring a grain finish's spirals are of.
fn spiral_3d(
    op: &OperationResult,
    r: &Spiral3dReport,
    whose: Option<&str>,
    u: Lengths,
    out: &mut Vec<Finding>,
) {
    for (name, s) in r.named() {
        let named = match (whose, name) {
            (Some(w), Some(n)) => capitalised(&format!("{w}, {n}: ")),
            (Some(w), None) => capitalised(&format!("{w}: ")),
            (None, Some(n)) => capitalised(&format!("{n}: ")),
            (None, None) => String::new(),
        };
        for said in s.said(r.stepover, u) {
            let (level, code) = match said.what {
                Saying::Sharp => (Level::Warn, "CC227"),
                Saying::TooWide => (Level::Warn, "CC228"),
                Saying::OffSpiral => (Level::Warn, "CC229"),
                Saying::Backward => (Level::Warn, "CC231"),
                Saying::Pieces => (Level::Note, "CC230"),
            };
            let f = finding(level, code, format!("{named}{}", said.summary), said.detail);
            out.push(
                match said.at.and_then(|p| nearest_move(op.path.as_ref(), p)) {
                    Some(i) => f.at(i),
                    None => f,
                },
            );
        }
        if s.flips_bounded > 0 {
            out.push(finding(
                Level::Note,
                "CC235",
                format!(
                    "{named}{} of the spiral {} blended before its surface was fully tidied.",
                    many(s.flips_bounded, "band", "bands"),
                    if s.flips_bounded == 1 { "was" } else { "were" }
                ),
                "The tidying stopped at its limit. The blend was still checked for false peaks, \
                 and none was found."
                    .into(),
            ));
        }
    }
}

/// What a grain finish found: where it refused, that alone, the stock giving
/// no grain (CC113) or steep ground no ring (CC114), and it cut nothing;
/// else its lines' sampling, and each ring's as a 3D spiral's.
fn grain_finish(op: &OperationResult, r: &GrainFinishReport, u: Lengths, out: &mut Vec<Finding>) {
    if let Some(refused) = &r.refused {
        let code = match refused {
            Refused::NoGrain | Refused::GrainDiffers => "CC113",
            Refused::NotRing { .. } => "CC114",
        };
        out.push(finding(
            Level::Fail,
            code,
            "This operation cut nothing, as it cannot be used here.".into(),
            refused.said(u),
        ));
        return;
    }
    sampling(&r.lines, out);
    finished(r.passes, NOTHING_IN_BOUNDARY, out);
    let rings = r.rings.len();
    for (k, ring) in r.rings.iter().enumerate() {
        sampling(&ring.sweep, out);
        coarsened(ring.coarsened, ring.pitch, u, out);
        ground_faults(&ring.faults, out);
        let whose = (rings > 1).then(|| format!("steep ring {}", k + 1));
        spiral_3d(op, ring, whose.as_deref(), u, out);
    }
}

/// The move of `path` that ends nearest `p`.
fn nearest_move(path: &Toolpath, p: DVec3) -> Option<usize> {
    path.moves()
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            a.to.distance_squared(p)
                .total_cmp(&b.to.distance_squared(p))
        })
        .map(|(i, _)| i)
}

/// What sampling a pass on the part found: parallel finishing's, and every
/// pass dropped onto the part.
fn sampling(r: &LayReport, out: &mut Vec<Finding>) {
    if r.refinement_limited > 0 {
        out.push(finding(
            Level::Warn,
            "CC201",
            format!(
                "In {}, the toolpath could not follow the model as closely as the tolerance \
                 asks.",
                many(r.refinement_limited, "place", "places")
            ),
            "The cut there is a little coarser than asked.".into(),
        ));
    }
    if r.discontinuities > 0 {
        out.push(finding(
            Level::Note,
            "CC203",
            format!(
                "The passes stop at a sudden step in the model's surface in {}.",
                many(r.discontinuities, "place", "places")
            ),
            "This is expected wherever the model has upright walls.".into(),
        ));
    }
    if r.wall_breaks > 0 {
        out.push(finding(
            Level::Note,
            "CC204",
            format!(
                "{} at a wall or a steep face.",
                many(r.wall_breaks, "pass is broken", "passes are broken")
            ),
            "At each, the tool lifts and goes back in under control instead of plunging.".into(),
        ));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests_left;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::test_support::{recheck, run_small};
    use camcraft_strategy::spiral_3d::SpiralFound;

    fn failed(checks: &Checks) -> Vec<&'static str> {
        checks.failures().map(|(_, f)| f.code).collect()
    }

    /// CC206 says the limit it counted material left from: 1 mm in wood,
    /// as it always said, and a metal's own.
    #[test]
    fn material_left_is_said_from_its_limit() {
        let verify = VerifyReport {
            leftover: 12,
            tallest_leftover_mm: 0.4,
            ..VerifyReport::default()
        };
        let places = [LeftoverPlace {
            area_mm2: 3.0,
            lo: glam::DVec2::new(1.0, 2.0),
            hi: glam::DVec2::new(3.0, 4.0),
            tallest_mm: 0.4,
        }];
        let said = |limit: f64| {
            leftover(&verify, &places, limit, Lengths::MM)
                .unwrap()
                .message
        };
        assert_eq!(
            said(1.0),
            "Stock is left more than 1 mm above the part in 1 place, 3.0 mm² in all and up to \
             0.40 mm high."
        );
        assert!(said(0.1).starts_with("Stock is left more than 0.1 mm above"));
        assert!(said(0.16).starts_with("Stock is left more than 0.16 mm above"));
    }

    /// A grain finish that refused fails its checks with the code for why,
    /// saying what to do: CC113 where the stock gives no grain, CC114 where
    /// its steep ground is no ring.
    #[test]
    fn a_refused_grain_finish_fails_saying_why() {
        let ran = run_small();
        let not_ring = Refused::NotRing {
            within: (glam::DVec2::new(-1.0, -2.0), glam::DVec2::new(3.0, 4.0)),
            at: glam::DVec2::new(1.0, 2.0),
            edges: 3,
            split: 30.0,
        };
        for (refused, code) in [(Refused::NoGrain, "CC113"), (not_ring, "CC114")] {
            let report = GrainFinishReport {
                refused: Some(refused.clone()),
                ..Default::default()
            };
            let checks = crate::test_support::recheck_as(&ran, StrategyDetail::GrainFinish(report));
            let f = checks
                .groups
                .iter()
                .flat_map(|g| &g.findings)
                .find(|f| f.code == code)
                .unwrap();
            assert_eq!(f.level, Level::Fail);
            assert_eq!(f.detail, refused.to_string());
        }
    }
    /// A 3D spiral's pieces off it and its going back round its middle are
    /// two findings, each its own code, each at the move nearest the first
    /// of them and saying where that is in the job's coordinates.
    #[test]
    fn a_3d_spiral_says_where_it_is_off_and_where_it_goes_back() {
        let ran = run_small();
        let report = Spiral3dReport {
            passes: 1,
            stepover: 1.0,
            spirals: vec![SpiralFound {
                passes: 1,
                off_spiral: 2,
                off_spiral_at: Some(DVec3::new(1.25, -2.5, 3.0)),
                backward: 3,
                backward_at: Some(DVec3::new(-4.0, 6.125, 0.5)),
                ..Default::default()
            }],
            ..Default::default()
        };
        let checks = crate::test_support::recheck_as(&ran, StrategyDetail::Spiral3d(report));
        let of = |code: &str| {
            checks
                .groups
                .iter()
                .flat_map(|g| &g.findings)
                .find(|f| f.code == code)
                .cloned()
                .unwrap()
        };
        let (off, back) = (of("CC229"), of("CC231"));
        assert_eq!((off.level, back.level), (Level::Warn, Level::Warn));
        assert!(off.message.contains("2 pieces"), "{off:?}");
        assert!(off.message.contains("X1.250 Y-2.500 Z3.000"), "{off:?}");
        assert!(back.message.contains("3 places"), "{back:?}");
        assert!(back.message.contains("X-4.000 Y6.125 Z0.500"), "{back:?}");
        assert!(off.at_move.is_some() && back.at_move.is_some());
        // One spiral is not named.
        assert!(!off.message.contains("spiral 1 of"), "{off:?}");
    }

    /// A 3D spiral wider than its stepover (CC228) says how wide, and why by
    /// what is so: its turns still too far apart where they were drawn, or
    /// only where the tool left them; and where a turn has nothing near
    /// enough to measure, how far that is, not an infinite width.
    #[test]
    fn a_3d_spiral_too_wide_says_how_wide_and_why() {
        let ran = run_small();
        let said = |apart: f64, held: f64, rounds: u32| {
            let report = Spiral3dReport {
                passes: 1,
                stepover: 0.8,
                spirals: vec![SpiralFound {
                    passes: 1,
                    apart: (0.1, apart),
                    held,
                    rounds,
                    ..Default::default()
                }],
                ..Default::default()
            };
            let checks = crate::test_support::recheck_as(&ran, StrategyDetail::Spiral3d(report));
            checks
                .groups
                .iter()
                .flat_map(|g| &g.findings)
                .find(|f| f.code == "CC228")
                .map(|f| (f.message.clone(), f.detail.clone()))
        };
        let closer = "Its turns were drawn closer 8 times and are still that far apart in \
                      places. A smaller stepover leaves less.";
        let never = "Its turns could not be brought closer together there.";
        let left = "This happens where the tool cannot follow the surface evenly, as at the \
                    bottom of a narrow slot. A smaller stepover does not change it.";
        let wide =
            "The 3D spiral's turns are up to 1.183 mm apart, more than its 0.800 mm stepover.";
        let far = "The 3D spiral's turns are more than 1.600 mm apart in places, and its \
                   stepover is 0.800 mm.";
        assert_eq!(said(0.808, 0.808, 8), None);
        assert_eq!(said(1.183, 0.9, 8), Some((wide.into(), closer.into())));
        assert_eq!(said(1.183, 0.9, 0), Some((wide.into(), never.into())));
        assert_eq!(said(1.183, 0.8, 8), Some((wide.into(), left.into())));
        assert_eq!(said(f64::INFINITY, 0.8, 8), Some((far.into(), left.into())));
    }

    /// Two whole spirals, one for each separate piece of ground, are two
    /// passes but no spiral cut in pieces (no CC230); what the second found
    /// names it.
    #[test]
    fn two_spirals_are_not_pieces_and_each_is_named() {
        let ran = run_small();
        let whole = SpiralFound {
            passes: 1,
            ..Default::default()
        };
        let report = Spiral3dReport {
            passes: 2,
            stepover: 1.0,
            spirals: vec![
                whole.clone(),
                SpiralFound {
                    backward: 1,
                    backward_at: Some(DVec3::new(-4.0, 6.125, 0.5)),
                    ..whole
                },
            ],
            ..Default::default()
        };
        let checks = crate::test_support::recheck_as(&ran, StrategyDetail::Spiral3d(report));
        let found: Vec<&Finding> = checks.groups.iter().flat_map(|g| &g.findings).collect();
        assert!(!found.iter().any(|f| f.code == "CC230"), "{found:?}");
        let back: Vec<&&Finding> = found.iter().filter(|f| f.code == "CC231").collect();
        assert_eq!(back.len(), 1, "{found:?}");
        assert!(
            back[0].message.starts_with("Spiral 2 of 2: "),
            "{:?}",
            back[0]
        );
    }

    /// A clean run passes every failure check, and says so check by check.
    #[test]
    fn a_clean_run_passes_its_checks() {
        let ran = run_small();
        assert!(ran.checks.passed(), "{:?}", ran.checks.failure_lines());
        let passed: Vec<&str> = ran
            .checks
            .groups
            .iter()
            .flat_map(|g| &g.findings)
            .filter(|f| f.level == Level::Pass)
            .map(|f| f.code)
            .collect();
        for code in [
            "CC101", "CC102", "CC103", "CC104", "CC105", "CC106", "CC107", "CC108", "CC112",
        ] {
            assert!(passed.contains(&code), "{code} not reported as passed");
        }
    }

    /// CC117, where the setup has fixtures, and only there: a low fence off to
    /// the side is kept clear of; a tall clamp there is not gone across from
    /// or to at the clearance height, at the first move or the last, until
    /// they are above it; and a clamp standing on the part fails it, named,
    /// at the first move that comes within its clearance.
    #[test]
    fn fixtures_are_kept_clear_on_every_move() {
        use camcraft_geom::synthetic::cuboid;
        use camcraft_toolpath::fixtures::PlacedFixture;
        use camcraft_toolpath::path::toolpath::Toolpath;
        use glam::dvec3;
        let ran = run_small();
        let code = |c: &Checks| {
            c.groups
                .iter()
                .flat_map(|g| &g.findings)
                .find(|f| f.code == "CC117")
                .cloned()
        };
        assert_eq!(code(&ran.checks), None, "no fixtures, no CC117");
        let s = ran.prepared.stock_bounds();
        let with = |name: &str, (lo, hi): (DVec3, DVec3), tamper: &dyn Fn(&mut Toolpath)| {
            let mut ran = ran.clone();
            std::sync::Arc::make_mut(&mut ran.prepared)
                .fixtures
                .push(PlacedFixture {
                    name: name.into(),
                    clearance: 5.0,
                    mesh: cuboid(lo, hi),
                });
            code(&recheck(&ran, tamper)).unwrap()
        };
        let aside = |top: f64| {
            (
                dvec3(s.max.x + 30.0, s.min.y, s.min.z),
                dvec3(s.max.x + 50.0, s.max.y, top),
            )
        };
        // A fence lower than the stock, 30 mm off it.
        let fence = with("fence", aside(s.max.z - 2.0), &|_| {});
        assert_eq!(fence.level, Level::Pass, "{fence:?}");
        assert!(fence.message.contains("'fence'"), "{fence:?}");
        // A clamp 20 mm over the stock there: the program comes and goes at
        // the clearance height, 5 mm over the stock.
        let tall = with("clamp", aside(s.max.z + 20.0), &|_| {});
        assert_eq!(tall.level, Level::Fail, "{tall:?}");
        assert_eq!(tall.at_move, Some(0), "{tall:?}");
        assert!(tall.detail.starts_with("The program starts at"), "{tall:?}");
        assert!(tall.message.contains("2 moves"), "{tall:?}");
        // Come to and left above it, it passes.
        let high = |p: &mut Toolpath| {
            let z = s.max.z + 30.0;
            let (first, last) = (p.moves()[0].to, p.moves().last().unwrap().to);
            let mut raised = Toolpath::new();
            raised.rapid_to(dvec3(first.x, first.y, z)).unwrap();
            raised.append(p.moves()).unwrap();
            raised.rapid_to(dvec3(last.x, last.y, z)).unwrap();
            *p = raised;
        };
        let above = with("clamp", aside(s.max.z + 20.0), &high);
        assert_eq!(above.level, Level::Pass, "{above:?}");
        // A clamp on the part, 2 mm over the stock: the rapids at the
        // clearance height and the cuts come within it.
        let c = s.center();
        let on = with(
            "clamp",
            (
                dvec3(c.x - 5.0, c.y - 5.0, s.min.z),
                dvec3(c.x + 5.0, c.y + 5.0, s.max.z + 2.0),
            ),
            &high,
        );
        assert_eq!(on.level, Level::Fail, "{on:?}");
        assert!(
            on.message
                .contains("first to 'clamp'. Do not run this program."),
            "{on:?}"
        );
        assert!(on.detail.contains("clearance of 'clamp', at X"), "{on:?}");
        assert!(on.at_move.is_some_and(|i| i > 0), "{on:?}");
    }

    /// A clamp 20 mm taller than the stock, 5 mm clear, beside it: the run
    /// comes to the first cut and leaves the last no lower than its top and
    /// clearance, higher than the operation's clearance height, which a
    /// drilling cycle would cross at too, and the program it makes passes
    /// every check, CC117 among them.
    #[test]
    fn a_run_comes_and_goes_over_a_clamp_and_passes() {
        use camcraft_job::{FixtureDef, FixturePlace, FixtureShape, Height, HeightRef};
        let mut job = crate::test_support::small_job();
        job.setups[0].fixtures.push(FixtureDef {
            name: "clamp".into(),
            shape: FixtureShape::Box {
                size: [20.0, 20.0],
                angle: 0.0,
                x: FixturePlace::Max { offset: 25.0 },
                y: FixturePlace::Center {},
                top: Height {
                    reference: HeightRef::StockTop,
                    offset: 20.0,
                },
            },
            clearance: 5.0,
        });
        let model = crate::load_job_model(std::path::Path::new("."), &job.models[0], job.tolerance)
            .unwrap();
        let models: crate::Models<'_> = [("hinge", &model)].into_iter().collect();
        let ran = crate::test_support::run_reading_chips_less_finely(&job, &models);
        assert!(ran.checks.passed(), "{:?}", ran.checks.failure_lines());
        let kept = ran
            .checks
            .groups
            .iter()
            .flat_map(|g| &g.findings)
            .find(|f| f.code == "CC117")
            .unwrap();
        assert_eq!(kept.level, Level::Pass, "{kept:?}");
        let over = ran.result.heights.stock_top + 25.0;
        let op = &ran.result.operations[0];
        assert!((op.clearance_z - over).abs() < 1e-9, "{}", op.clearance_z);
        let moves = op.path.moves();
        assert!((moves[0].to.z - over).abs() < 1e-9, "{:?}", moves[0]);
        assert!((moves.last().unwrap().to.z - over).abs() < 1e-9);
        // Without it, at the clearance height, 5 mm over the stock.
        let plain = run_small();
        let first = plain.result.operations[0].path.moves()[0].to.z;
        assert!((first - (plain.result.heights.stock_top + 5.0)).abs() < 1e-9);
    }

    /// CC106 holds a program's first and last moves over the stock as it
    /// stood before the operation: passed, it says the height it comes and
    /// goes at; with the stock taken to stand higher than they are, it fails
    /// at the first, how far into the stock it would cross.
    #[test]
    fn a_program_that_comes_or_goes_under_the_stock_fails_cc106() {
        let ran = run_small();
        let mut op = ran.result.operations[0].clone();
        let stood = op.stood_z.unwrap();
        assert!(
            (stood - ran.result.heights.stock_top).abs() < 1e-4,
            "{stood}"
        );
        let kept = rapids_kept_out(&op, 0.05, Lengths::MM);
        assert_eq!(kept.level, Level::Pass, "{kept:?}");
        let moves = op.path.moves();
        let (first, last) = (moves[0].to.z, moves.last().unwrap().to.z);
        assert!(
            kept.detail.starts_with(&format!(
                "The program starts and ends at Z{:.3} or higher",
                first.min(last)
            )),
            "{kept:?}"
        );
        op.stood_z = Some(first.max(last) + 10.0);
        let low = rapids_kept_out(&op, 0.05, Lengths::MM);
        assert_eq!(low.level, Level::Fail, "{low:?}");
        assert_eq!(low.at_move, Some(0));
        assert!(
            low.message
                .starts_with(&format!("The program starts and ends at Z{first:.3}")),
            "{low:?}"
        );
        assert_eq!(
            low.detail,
            format!(
                "Up to {:.2} mm into the stock. Raise the operation's heights.",
                first.max(last) + 10.0 - first.min(last)
            )
        );
        // Gone up out of it at the end, only its start is under it.
        let end = moves.last().unwrap().to;
        std::sync::Arc::make_mut(&mut op.path)
            .rapid_to(end + glam::dvec3(0.0, 0.0, 20.0))
            .unwrap();
        let start = rapids_kept_out(&op, 0.05, Lengths::MM);
        assert!(
            start.message.starts_with("The program starts at Z"),
            "{start:?}"
        );
    }

    /// A rapid down beside the part, as far into its side as a negative stock to
    /// leave has the operation cut, is where the cut was asked to be: it fails
    /// (CC102) only in a job that did not ask.
    #[test]
    fn a_rapid_beside_a_side_cut_past_the_part_as_asked_passes() {
        use crate::test_support::{recheck_job, small_job};
        use glam::dvec3;
        let ran = run_small();
        let b = ran.prepared.part.bounds().unwrap();
        let over = ran.result.operations[0].path.moves()[0].to.z;
        // A 6 mm ball 0.19 mm into the part where that is farthest to the left,
        // down until its side is past the part's bottom.
        let corners = ran.prepared.part.vertices().iter();
        let left = corners.min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
        let beside = (left.x - 3.0 + 0.19, left.y);
        let rapid = |leave: f64| {
            let mut job = small_job();
            let passes = &mut job.setups[0].operations[0].passes;
            passes.stock_to_leave.radial = leave;
            let checks = recheck_job(&job, &ran, |p| {
                for z in [over, b.min.z - 3.0, over] {
                    p.rapid_to(dvec3(beside.0, beside.1, z)).unwrap();
                }
            });
            let found = checks.groups.iter().flat_map(|g| &g.findings);
            found
                .filter(|f| f.code == "CC102")
                .map(|f| f.level)
                .collect::<Vec<_>>()
        };
        assert_eq!(rapid(0.0), [Level::Fail]);
        assert_eq!(rapid(-0.2), [Level::Pass]);
    }

    /// Each failure the checks exist for is found, and found at its move, from the
    /// path alone: the engine's own reports still say all is well.
    #[test]
    fn the_checks_find_what_is_wrong_with_a_path() {
        use camcraft_toolpath::path::toolpath::MoveRole;
        use glam::dvec3;
        let ran = run_small();
        let b = ran.prepared.part.bounds().unwrap();
        let mid = b.center();

        // Where the program came and went, over the stock: each change below
        // goes back up there, so it ends where CC106 asks.
        let over = ran.result.operations[0].path.moves()[0].to.z;

        // A rapid straight through the middle of the part.
        let c = recheck(&ran, |p| {
            p.rapid_to(dvec3(b.min.x - 10.0, mid.y, mid.z)).unwrap();
            p.rapid_to(dvec3(b.max.x + 10.0, mid.y, mid.z)).unwrap();
            p.rapid_to(dvec3(b.max.x + 10.0, mid.y, over)).unwrap();
        });
        assert_eq!(failed(&c), ["CC102"]);
        // At one of the two added rapids: the first also cuts through the part on
        // its way down.
        let at = c.failures().next().unwrap().1.at_move.unwrap();
        assert!(at >= ran.result.operations[0].path.len(), "{at}");

        // A plunge that travels sideways.
        let c = recheck(&ran, |p| {
            let at = p.moves().last().unwrap().to;
            p.feed_to(at + dvec3(3.0, 0.0, -1.0), MoveRole::Plunge, 300.0)
                .unwrap();
        });
        assert_eq!(failed(&c), ["CC103"]);

        // A hole the linker never filled.
        let c = recheck(&ran, |p| {
            let at = p.moves().last().unwrap().to;
            p.feed_to(at + dvec3(1.0, 0.0, 0.0), MoveRole::Link, 300.0)
                .unwrap();
        });
        assert_eq!(failed(&c), ["CC101"]);

        // A plunge at cutting feed, in short moves.
        let c = recheck(&ran, |p| {
            let at = p.moves().last().unwrap().to;
            for k in 1..=5 {
                let k = f64::from(k);
                p.feed_to(at + dvec3(0.001 * k, 0.0, -0.3 * k), MoveRole::Cut, 300.0)
                    .unwrap();
            }
        });
        assert_eq!(failed(&c), ["CC105"]);
    }

    /// CC111: camcraft's program keeps the clearance of the face it avoids,
    /// and passes; one that cuts across it, a little above the face but
    /// inside its clearance, fails, and only that.
    #[test]
    fn a_program_inside_an_avoided_clearance_fails() {
        use camcraft_job::{FeatureRef, SurfaceAction, SurfaceGroup};
        use camcraft_toolpath::path::toolpath::MoveRole;
        use glam::dvec3;
        let mut job = crate::test_support::small_job();
        let model = crate::load_job_model(std::path::Path::new("."), &job.models[0], job.tolerance)
            .unwrap();
        // The hinge's highest face looking straight up, by the middle of its
        // highest triangle.
        let mesh = model.body.mesh();
        let (t, middle) = (0..mesh.len())
            .filter_map(|t| {
                let [a, b, c] = mesh.triangle(t)?;
                let up = (b - a).cross(c - a).normalize().z > 0.999;
                up.then_some((t, (a + b + c) / 3.0))
            })
            .max_by(|x, y| x.1.z.total_cmp(&y.1.z))
            .unwrap();
        let face = model
            .body
            .topology()
            .face_of(u32::try_from(t).unwrap())
            .unwrap();
        job.setups[0].operations[0]
            .surfaces
            .groups
            .push(SurfaceGroup {
                action: SurfaceAction::Avoid,
                radial: 1.0,
                axial: 1.0,
                faces: vec![FeatureRef {
                    model: "hinge".into(),
                    index: face,
                    at: middle.to_array(),
                }],
            });
        let models: crate::Models<'_> = [("hinge", &model)].into_iter().collect();
        let ran = crate::run_setup(&job, 0, &models).unwrap();
        assert!(ran.checks.passed(), "{:?}", ran.checks.failure_lines());
        let kept = ran.checks.groups[1]
            .findings
            .iter()
            .find(|f| f.code == "CC111")
            .unwrap();
        assert_eq!(kept.level, Level::Pass, "{kept:?}");

        // Across the face, half a millimetre above it: within its clearance.
        let in_it = middle + dvec3(0.0, 0.0, 0.5);
        let c = crate::test_support::recheck_job(&job, &ran, |p| {
            p.rapid_to(in_it).unwrap();
            p.feed_to(in_it + dvec3(0.5, 0.0, 0.0), MoveRole::Cut, 1000.0)
                .unwrap();
        });
        assert_eq!(failed(&c), ["CC111"]);
        let (_, f) = c.failures().next().unwrap();
        assert_eq!(f.at_move, Some(ran.result.operations[0].path.len() + 1));
    }

    /// CC112: camcraft's program keeps out of the part, and passes; one cut
    /// added that runs a fifth of a millimetre into the hinge's highest face
    /// fails, at that move, and only that, whatever the simulated material
    /// said.
    #[test]
    fn a_program_that_cuts_into_the_part_fails() {
        use camcraft_toolpath::path::toolpath::MoveRole;
        use glam::dvec3;
        let ran = run_small();
        let kept = ran.checks.groups[1]
            .findings
            .iter()
            .find(|f| f.code == "CC112")
            .unwrap();
        assert_eq!(kept.level, Level::Pass, "{kept:?}");
        let mesh = &ran.prepared.part;
        let middle = (0..mesh.len())
            .filter_map(|t| {
                let [a, b, c] = mesh.triangle(t)?;
                let up = (b - a).cross(c - a).normalize().z > 0.999;
                up.then_some((a + b + c) / 3.0)
            })
            .max_by(|x, y| x.z.total_cmp(&y.z))
            .unwrap();
        // Back up out of it, to where the program came and went, over the
        // stock, as CC106 asks.
        let over = ran.result.operations[0].path.moves()[0].to.z;
        let c = recheck(&ran, |p| {
            p.rapid_to(middle + dvec3(0.0, 0.0, 0.2)).unwrap();
            p.feed_to(middle + dvec3(0.5, 0.0, -0.2), MoveRole::Cut, 1000.0)
                .unwrap();
            p.feed_to(
                (middle + dvec3(0.5, 0.0, 0.0)).truncate().extend(over),
                MoveRole::Retract,
                1000.0,
            )
            .unwrap();
        });
        assert_eq!(failed(&c), ["CC112"]);
        let (_, f) = c.failures().next().unwrap();
        assert_eq!(f.at_move, Some(ran.result.operations[0].path.len() + 1));
        assert!(f.detail.contains("past the 0.050 mm tolerance"), "{f:?}");
    }

    /// In a job in inches the checks say their lengths in inches, to a place
    /// more than in millimetres, as the app's fields do: CC107's depth into
    /// the model, CC108's into the stock, CC112's depth, tolerance and place.
    /// The same run in millimetres says what it always said.
    #[test]
    fn a_job_in_inches_is_told_in_inches() {
        use camcraft_engine::run::Contact;
        use camcraft_job::LengthUnit;
        use camcraft_toolpath::cutter::assembly::PieceKind;
        use camcraft_toolpath::path::toolpath::MoveRole;
        use glam::dvec3;
        let mut ran = run_small();
        ran.result.verify.gouged = 3;
        ran.result.verify.deepest_gouge_mm = 0.412;
        let at = ran.result.operations[0].path.len() / 2;
        ran.result.operations[0].contacts = vec![Contact {
            at,
            piece: PieceKind::Shank,
            depth: 0.5,
        }];
        let mesh = &ran.prepared.part;
        let middle = (0..mesh.len())
            .filter_map(|t| {
                let [a, b, c] = mesh.triangle(t)?;
                let up = (b - a).cross(c - a).normalize().z > 0.999;
                up.then_some((a + b + c) / 3.0)
            })
            .max_by(|x, y| x.z.total_cmp(&y.z))
            .unwrap();
        let over = ran.result.operations[0].path.moves()[0].to.z;
        let gouge = |p: &mut camcraft_toolpath::path::toolpath::Toolpath| {
            p.rapid_to(middle + dvec3(0.0, 0.0, 0.2)).unwrap();
            p.feed_to(middle + dvec3(0.5, 0.0, -0.2), MoveRole::Cut, 1000.0)
                .unwrap();
            p.feed_to(
                (middle + dvec3(0.5, 0.0, 0.0)).truncate().extend(over),
                MoveRole::Retract,
                1000.0,
            )
            .unwrap();
        };
        let said = |unit: LengthUnit| {
            let mut job = crate::test_support::small_job();
            job.unit = unit;
            let c = crate::test_support::recheck_job(&job, &ran, gouge);
            let of = |code: &str| {
                c.groups
                    .iter()
                    .flat_map(|g| &g.findings)
                    .find(|f| f.code == code && f.level == Level::Fail)
                    .cloned()
                    .unwrap()
            };
            (of("CC107"), of("CC108"), of("CC112"))
        };
        let (cc107, cc108, cc112) = said(LengthUnit::Inch);
        assert_eq!(
            cc107.message,
            "The program cuts into the model, up to 0.0162 in deep."
        );
        assert!(cc108.detail.starts_with("Up to 0.020 in deep"), "{cc108:?}");
        assert!(
            cc112.detail.contains("past the 0.0020 in tolerance"),
            "{cc112:?}"
        );
        let first = dvec3(middle.x + 0.5, middle.y, middle.z - 0.2) / 25.4;
        assert!(
            cc112.detail.contains(&format!(
                "The first is at X{:.4} Y{:.4} Z{:.4}.",
                first.x, first.y, first.z
            )),
            "{cc112:?}"
        );
        assert!(!cc112.detail.contains(" mm"), "{cc112:?}");
        let (cc107, cc108, cc112) = said(LengthUnit::Mm);
        assert_eq!(
            cc107.message,
            "The program cuts into the model, up to 0.412 mm deep."
        );
        assert!(cc108.detail.starts_with("Up to 0.50 mm deep"), "{cc108:?}");
        assert!(
            cc112.detail.contains("past the 0.050 mm tolerance"),
            "{cc112:?}"
        );
    }

    /// What adaptive clearing left no thicker than the stock to leave is
    /// told apart in CC248 and not counted as left; a level that ended on a
    /// bound fails the checks (CC115), saying how much it left and where.
    #[test]
    fn a_level_ended_on_a_bound_fails_and_stock_thin_pieces_are_told_apart() {
        use camcraft_strategy::adaptive::{AdaptiveReport, LeftWhy, Leftover};
        let ran = run_small();
        let left = |area: f64, why: LeftWhy, within: (u64, f64)| Leftover {
            z: -3.0,
            area,
            volume: area * 2.0,
            width: 0.4,
            at: glam::DVec2::new(1.0, 2.0),
            why,
            room: (0.0, 0.0, 0.0),
            within,
        };
        let findings = |report: AdaptiveReport| {
            let checks = crate::test_support::recheck_as(&ran, StrategyDetail::Adaptive(report));
            checks
                .groups
                .iter()
                .flat_map(|g| g.findings.clone())
                .filter(|f| matches!(f.code, "CC115" | "CC248"))
                .collect::<Vec<_>>()
        };
        // Only pieces within the stock: told, nothing counted as left.
        let thin = findings(AdaptiveReport {
            passes: 1,
            leftovers: vec![left(0.0, LeftWhy::Ended, (3, 0.25))],
            ..Default::default()
        });
        assert_eq!(thin.len(), 1, "{thin:?}");
        assert_eq!(thin[0].code, "CC248");
        assert_eq!(thin[0].level, Level::Note);
        assert!(
            thin[0]
                .message
                .starts_with("Adaptive clearing left nothing"),
            "{thin:?}"
        );
        assert!(thin[0].detail.contains("3 pieces, 0.25 mm²"), "{thin:?}");
        // Two reasons on one level: one level, and each told with its own.
        let two = findings(AdaptiveReport {
            passes: 1,
            leftovers: vec![
                left(2.0, LeftWhy::OverLimit, (0, 0.0)),
                left(1.0, LeftWhy::NoWayAlong, (0, 0.0)),
            ],
            ..Default::default()
        });
        assert_eq!(two.len(), 1, "{two:?}");
        assert!(
            two[0]
                .message
                .contains("3.0 mm² it could reach, on 1 level,"),
            "{two:?}"
        );
        for why in ["over the load limit", "no pass along it took any"] {
            assert!(two[0].detail.contains(why), "{two:?}");
        }
        // A bound: a failure, and the note as before.
        let bound = findings(AdaptiveReport {
            passes: 1,
            leftovers: vec![left(12.5, LeftWhy::Bound, (0, 0.0))],
            ..Default::default()
        });
        let fail = bound.iter().find(|f| f.code == "CC115").unwrap();
        assert_eq!(fail.level, Level::Fail);
        assert!(fail.message.contains("12.5 mm²"), "{fail:?}");
        assert!(fail.detail.contains("X1.000 Y2.000 Z-3.000"), "{fail:?}");
        assert!(bound.iter().any(|f| f.code == "CC248"));
    }

    /// A piece left too small for the places a note is written to is told as
    /// small as it is, not as nothing left.
    #[test]
    fn a_crumb_adaptive_clearing_left_is_not_told_as_nothing() {
        use camcraft_strategy::adaptive::{AdaptiveReport, LeftWhy, Leftover};
        let report = AdaptiveReport {
            leftovers: vec![Leftover {
                z: 6.0,
                area: 0.04,
                volume: 0.12,
                width: 0.22,
                at: glam::DVec2::new(1.0, 2.0),
                why: LeftWhy::NoWayAlong,
                room: (0.0, 0.0, 0.0),
                within: (1, 0.003),
            }],
            ..Default::default()
        };
        let told = adaptive_leftovers(&report, Lengths::MM).unwrap();
        assert_eq!(
            told.message,
            "Adaptive clearing left 0.04 mm² it could reach, on 1 level, about 0.12 mm³ in all."
        );
        assert!(
            told.detail.starts_with("0.04 mm², 0.22 mm wide"),
            "{told:?}"
        );
        assert!(
            told.detail.contains("1 piece, 0.003 mm² in all"),
            "{told:?}"
        );
        // On a level that ended on a bound, with the piece told apart.
        let mut report = report;
        report.leftovers[0].why = LeftWhy::Bound;
        let bound = adaptive_bound(&report, Lengths::MM).unwrap();
        assert!(bound.message.contains("left 0.043 mm² that"), "{bound:?}");
        assert!(bound.detail.starts_with("0.043 mm² left at"), "{bound:?}");
    }

    #[test]
    fn thousands_are_grouped() {
        assert_eq!(thousands(18000), "18,000");
        assert_eq!(thousands(900), "900");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }
}
