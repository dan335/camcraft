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

use camcraft_core::arrange::{Arrangement, Laid, PartLaid};
use camcraft_core::cutter::allowance::{Allowance, EffectiveTool};
use camcraft_core::cutter::assembly::Assembly;
use camcraft_core::cutter::dropcutter::{DropCutter, DropTest};
use camcraft_core::cutter::tool::ToolProfile;
use camcraft_core::fixtures::Fixtures;
use camcraft_core::job::{Job, Operation, Setup, StockSpec};
use camcraft_core::path::toolpath::{MoveRole, PLUNGE_RATIO, Toolpath};
use camcraft_core::run::{
    Gouges, Incursion, MeantPart, OperationResult, RunError, StrategyDetail, cutting_tool, gouges,
    part_surfaces,
};
use camcraft_core::setup::{Bodies, Prepared};
use camcraft_core::strategy::GroundFaults;
use camcraft_core::strategy::grain_finish::{GrainFinishReport, Refused};
use camcraft_core::strategy::lay::LayReport;
use camcraft_core::strategy::spiral_3d::{Saying, Spiral3dReport};
use camcraft_sim::stock::{LeftoverPlace, Openings, VerifyReport};
use glam::DVec3;
use rayon::prelude::*;

use crate::chips::Worked;
use crate::model::quoted;
use crate::say::{trimmed, xyz};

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
                "starts from what {all} left, {} passed its checks",
                if from.len() > 1 {
                    "each of which"
                } else {
                    "which"
                }
            ),
            String::new(),
        )
    } else {
        finding(
            Level::Fail,
            "CC116",
            format!(
                "starts from what {} left, which did not pass {} checks: do not run this \
                 program",
                quoted(failed.iter().copied()),
                if failed.len() > 1 { "their" } else { "its" }
            ),
            format!(
                "this setup is planned and checked against the stock {all} left; make \
                 {} pass first",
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
/// are the models' own, reported as they are.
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
) -> Checks {
    debug_assert_eq!(operations.len(), worked.len(), "one worked out for each");
    let mut groups = Vec::with_capacity(operations.len() + 1);
    let mut findings = setup_findings(verify, (verify_budget, leftover_limit), model_warnings);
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
    // The setup's fixtures, once for them all: none where it has none.
    let fixtures = Fixtures::of(&prepared.fixtures);
    // The machine, where the job says how it moves: CC236 and CC237, and the
    // speeds the chips are worked out at.
    let resolution = crate::sense::resolution_of(job, setup, machine);
    // The machine as it is, whether or not it says how it moves: CC118,
    // CC119 and CC250, where it says what its spindle does.
    let spindle = machine.and_then(|name| Some((name, job.machines.get(name)?)));
    // The metal the setup's stock is, where it is one: CC254.
    let metal = job.setups.get(setup).and_then(|s| job.metal_of(s));
    // The machine where it says how it moves: its name.
    let moving = crate::timing::motion_of(job, machine).map(|(name, _)| name);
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
            let tool = spec
                .and_then(|spec| job.tool_for(spec))
                .and_then(|t| t.build().ok())
                .and_then(|t| EffectiveTool::of(&t, Allowance::none()).ok());
            let mut findings = operation_findings(op, tool.as_ref(), &cutter, job.tolerance);
            // CC256, where it goes below the stock's bottom unasked.
            let floor = crate::below_stock::floor(op, &heights);
            findings.extend(crate::below_stock::finding_of(
                &op.path,
                (floor, heights.stock_bottom),
                job.tolerance,
            ));
            // CC112, and CC226 where it was to leave stock.
            if let Some(spec) = spec {
                findings.extend(part_kept(job, spec, op, meant.as_ref(), (prepared, bodies)));
            }
            // CC111, where it keeps clear of some of the part.
            if let Some(spec) = spec.filter(|s| s.surfaces.avoids_any()) {
                findings.push(clearances_kept(job, spec, op, (prepared, bodies)));
            }
            // CC117, where the setup has fixtures, and CC249, what they made
            // it leave.
            if !fixtures.is_empty() {
                findings.push(crate::fixtures::kept(job, spec, op, &fixtures));
            }
            findings.extend(crate::fixtures::left(op));
            // CC259, where its tabs hold less than half the height asked.
            findings.extend(tabs_hold(op));
            if let (Some(name), Some(planned)) = (moving, &worked.planned) {
                findings.extend(crate::timing::findings(name, planned));
            }
            if let Some((name, def)) = spindle {
                findings.extend(crate::spindle::findings(name, def, op));
            }
            // CC120, where its tool says it does not cut at its centre, and
            // CC254, in a metal.
            if let Some(tool) = spec.and_then(|s| job.tool_for(s)) {
                findings.extend(crate::plunge::finding(tool, op, job.tolerance));
                if let Some(metal) = metal {
                    findings.extend(crate::coolant::finding(metal, tool, op.coolant));
                }
            }
            // The chips: CC238 where it clears material, CC239, and CC240
            // where the stock gives a grain.
            let clears = spec.is_some_and(|s| s.strategy.uses().clears);
            findings.extend(crate::chips::findings(op, worked, moving, clears));
            // CC255, where it asks to use the grain and there is none to use.
            if let (Some(spec), Some(s)) = (spec, job.setups.get(setup)) {
                findings.extend(crate::chips::grain_unused(job, s, spec, op));
            }
            // What cutting a metal asks of the spindle and the tool: CC251 to
            // CC253.
            findings.extend(crate::power::findings(
                job, spec, op, worked, moving, spindle,
            ));
            // Whether the path makes sense: CC241 to CC246; a lift that went
            // over a fixture, its tool held as the moves between cuts are
            // planned, all of each clearance kept, not one that could have
            // stayed down.
            let over_fixtures = spec.and_then(|s| crate::sense::held_over(job, s, op, &fixtures));
            if let Some(spec) = spec
                && let Some(sense) = crate::sense::sense_of(
                    op,
                    spec,
                    worked.planned.as_ref(),
                    (over_fixtures.as_ref(), worked.surface.as_ref()),
                )
            {
                findings.extend(crate::sense::findings(
                    &op.path,
                    &crate::sense::asked(spec, op.spindle),
                    &sense,
                    resolution,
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
fn adaptive_guards(r: &camcraft_core::strategy::adaptive::AdaptiveReport) -> Option<Finding> {
    let hit: Vec<String> = r
        .guards
        .counts()
        .filter(|(g, n)| g.tells() && *n > 0)
        .map(|(g, n)| match r.guards.first(g) {
            Some(at) => format!("{n} {}, the first at {}", g.says(), xyz(at)),
            None => format!("{n} {}", g.says()),
        })
        .collect();
    if hit.is_empty() {
        return None;
    }
    Some(finding(
        Level::Note,
        "CC247",
        format!("adaptive clearing fell back on a guard: {}", hit.join("; ")),
        "each is a guard, cap or fallback it falls back on where the part or the load is \
         one it does not clear as it is meant to there; look at the path there"
            .into(),
    ))
}

/// CC248: what adaptive clearing could reach and left, worth a pass by the
/// job's tolerance and thicker than the stock it is to leave on the part's
/// sides: each level's, with how wide it is at its widest, a point in it, and
/// why it was left (decision 0066); and, told apart, the pieces it left no
/// thicker than that stock, which a finish takes.
fn adaptive_leftovers(r: &camcraft_core::strategy::adaptive::AdaptiveReport) -> Option<Finding> {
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
    let mut levels: Vec<String> = left
        .iter()
        .map(|l| {
            let room = if l.room.0 > 0.0 {
                format!(
                    ", the tool's centre having {:.2} mm² over it, {:.2} mm wide and {:.2} mm along",
                    l.room.0, l.room.1, l.room.2
                )
            } else {
                String::new()
            };
            format!(
                "{:.1} mm², {:.2} mm wide at its widest, at {}: {}{room}",
                l.area,
                l.width,
                xyz(l.at.extend(l.z)),
                l.why.says()
            )
        })
        .collect();
    if pieces > 0 {
        levels.push(format!(
            "and {pieces} piece(s), {within:.2} mm² in all, no thicker than the stock it is to \
             leave on the part's sides, which the finish takes, not counted as left"
        ));
    }
    let message = if left.is_empty() {
        "nothing the tool could reach was left thicker than the stock it is to leave on \
         the part's sides"
            .to_string()
    } else {
        format!(
            "{area:.1} mm² the tool could reach was left on {} level(s), about {volume:.0} mm³",
            left.len(),
        )
    };
    Some(finding(Level::Note, "CC248", message, levels.join("; ")))
}

/// CC115: a level of adaptive clearing that ended on a bound on its work,
/// its passes, its steps or passes in a row that cut nothing, with how much
/// it left and where: the program was cut short of what it is for, and is
/// not to be run.
fn adaptive_bound(r: &camcraft_core::strategy::adaptive::AdaptiveReport) -> Option<Finding> {
    use camcraft_core::strategy::adaptive::LeftWhy;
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
                "{:.1} mm² left at {}",
                l.area + l.within.1,
                xyz(l.at.extend(l.z))
            )
        })
        .collect();
    Some(finding(
        Level::Fail,
        "CC115",
        format!(
            "adaptive clearing ended {} level(s) on a bound on its work, leaving {area:.1} mm² \
             the tool could reach: do not run this program",
            bound.len()
        ),
        format!(
            "{}; a level is bounded in its passes, its steps and the passes in a row that cut \
             nothing, and this one reached it: look at the path there, and report it",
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
/// [`camcraft_core::run::leftover_limit`]), whoever left it and why, as the simulator finds it: how much and how tall, and,
/// place by place, the largest, each with how much, where and how tall, so a
/// person can find it on the part. A note: a cutter cannot reach everywhere,
/// a round one into a square corner among them, and an operation may be told
/// to leave material, as a facing held back from a side.
fn leftover(verify: &VerifyReport, places: &[LeftoverPlace], limit: f64) -> Option<Finding> {
    if verify.leftover == 0 {
        return None;
    }
    let area: f64 = places.iter().map(|p| p.area_mm2).sum();
    let mut said: Vec<String> = places
        .iter()
        .take(PLACES_SAID)
        .map(|p| {
            format!(
                "{:.1} mm² from X{:.3} Y{:.3} to X{:.3} Y{:.3}, up to {:.2} mm",
                p.area_mm2, p.lo.x, p.lo.y, p.hi.x, p.hi.y, p.tallest_mm
            )
        })
        .collect();
    if places.len() > PLACES_SAID {
        said.push(format!("and {} smaller", places.len() - PLACES_SAID));
    }
    Some(finding(
        Level::Note,
        "CC206",
        format!(
            "stock left more than {} mm above the part in {} place(s), {area:.1} mm² in \
             all, up to {:.2} mm",
            trimmed(limit, 2),
            places.len(),
            verify.tallest_leftover_mm
        ),
        format!(
            "{}: where no cutter reached, as a round one cannot into a square corner, or an \
             operation was told to leave it",
            said.join("; ")
        ),
    ))
}

/// CC259: an operation's tabs that hold less than half the height asked of
/// them, in the stock as it stood before the operation cut
/// ([`OperationResult::tabs`]): a tab's height is measured from the cut's
/// floor, so a cut below the stock's bottom, or a block cut thinner from the
/// other side, leaves it standing in less stock, or in none, and the part
/// held by nothing.
fn tabs_hold(op: &OperationResult) -> Option<Finding> {
    let tabs = op.tabs.as_ref().filter(|t| t.asked > 0.0)?;
    let weak: Vec<&([f64; 2], f64)> = tabs
        .held
        .iter()
        .filter(|(_, held)| *held < tabs.asked / 2.0)
        .collect();
    let (first, _) = weak.first()?;
    let most = weak.iter().map(|(_, h)| *h).fold(0.0, f64::max);
    let least = weak.iter().map(|(_, h)| *h).fold(f64::INFINITY, f64::min);
    let held = if most - least < 0.05 {
        format!("{most:.1} mm of stock")
    } else {
        format!("{most:.1} mm of stock or less")
    };
    Some(finding(
        Level::Warn,
        "CC259",
        format!(
            "{} of {} tabs hold {held}; {} mm was asked",
            weak.len(),
            tabs.held.len(),
            trimmed(tabs.asked, 2)
        ),
        format!(
            "the first is at X{:.3} Y{:.3}. A tab's height is measured up from the bottom of \
             the cut. The cut goes below the stock's bottom, or the stock is thinner there than \
             its block, so less of each tab stands in the stock. The part may come loose \
             before the cut ends. Make the tabs taller, or give the cut a Bottom no lower than \
             the stock's bottom",
            first[0], first[1]
        ),
    ))
}

/// CC258: stock the setup leaves standing where the part has an opening no
/// tool of it fits into (`openings`), more than the leftover limit above the
/// part's bottom: a hole, slot or gap narrower than its narrowest tool
/// ([`camcraft_sim::stock::PartSurface::openings`]). No column of the part is
/// under it, so CC206 cannot see it, and the part is not made as drawn. Said
/// as CC206 says its places: how many, how much in all, how tall, and the
/// largest, each where.
pub(crate) fn opened(places: &[LeftoverPlace], openings: Option<&Openings>) -> Option<Finding> {
    let openings = openings.filter(|_| !places.is_empty())?;
    let area: f64 = places.iter().map(|p| p.area_mm2).sum();
    let tallest = places.iter().map(|p| p.tallest_mm).fold(0.0, f64::max);
    let mut said: Vec<String> = places
        .iter()
        .take(PLACES_SAID)
        .map(|p| {
            format!(
                "{:.1} mm² from X{:.3} Y{:.3} to X{:.3} Y{:.3}, up to {:.2} mm",
                p.area_mm2, p.lo.x, p.lo.y, p.hi.x, p.hi.y, p.tallest_mm
            )
        })
        .collect();
    if places.len() > PLACES_SAID {
        said.push(format!("and {} smaller", places.len() - PLACES_SAID));
    }
    Some(finding(
        Level::Warn,
        "CC258",
        format!(
            "stock is left in {} place(s) where the part has a hole, slot or gap narrower than \
             every tool of the setup, {area:.1} mm² in all, up to {tallest:.2} mm high",
            places.len()
        ),
        format!(
            "{}. The narrowest tool is {} mm across and does not fit there, so the part is not \
             cut as it is drawn. Cut the opening with a narrower tool, or make it wider in the \
             model",
            said.join("; "),
            trimmed(2.0 * openings.radius(), 2)
        ),
    ))
}

fn setup_findings(
    (verify, places): (&VerifyReport, &[LeftoverPlace]),
    (budget, limit): (f64, f64),
    model_warnings: &[String],
) -> Vec<Finding> {
    let mut out = Vec::new();
    out.push(if verify.gouged == 0 {
        finding(
            Level::Pass,
            "CC107",
            "simulator: finished stock is nowhere below the part".into(),
            format!(
                "{} column(s) compared, budget {budget:.3} mm",
                thousands(verify.compared)
            ),
        )
    } else {
        finding(
            Level::Fail,
            "CC107",
            format!(
                "simulator: finished stock is below the part in {} column(s)",
                thousands(verify.gouged)
            ),
            format!("deepest {:.3} mm", verify.deepest_gouge_mm),
        )
    });
    out.extend(leftover(verify, places, limit));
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
                    format!("sheet '{name}' was not arranged"),
                    format!(
                        "it waits for {}",
                        quoted(missing.iter().map(String::as_str))
                    ),
                ));
                continue;
            }
            Some(Laid::Failed(e)) => {
                out.push(finding(
                    Level::Fail,
                    "CC109",
                    format!("sheet '{name}' cannot be arranged"),
                    e.to_string(),
                ));
                continue;
            }
            None => {
                out.push(finding(
                    Level::Fail,
                    "CC109",
                    format!("sheet '{name}' was not arranged"),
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
                    (1, _) => format!("sheet '{name}' is too small for '{model}'"),
                    (_, true) => format!(
                        "sheet '{name}' is too small for '{model}': none of its {copies} copies \
                         is placed"
                    ),
                    (_, false) => {
                        format!("sheet '{name}' is too small for {too_large} of {copies} '{model}'")
                    }
                };
                let detail = "it does not fit inside the border at any turn it may take";
                out.push(finding(Level::Fail, "CC109", why, detail.into()));
                left_out = true;
            }
            let no_room = p.no_room();
            if no_room > 0 {
                let (why, detail) = if copies == 1 {
                    (
                        format!("sheet '{name}' has no room for '{model}'"),
                        "it fits alone, but not beside the others",
                    )
                } else {
                    (
                        format!("sheet '{name}' has no room for {no_room} of {copies} '{model}'"),
                        "each fits alone, but not beside the others",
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
                    format!("sheet '{name}' holds all {placed} of its models")
                }
                [one] => format!(
                    "sheet '{name}' holds all {placed} copies of '{}'",
                    one.model
                ),
                _ => format!(
                    "sheet '{name}' holds all {placed} copies of its {} models",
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
                1 => format!("'{}'", p.model),
                _ => format!("every copy of '{}'", p.model),
            };
            for (by, side) in [(above, "above"), (below, "below")] {
                if by > tolerance {
                    outside = true;
                    out.push(finding(
                        Level::Fail,
                        "CC110",
                        format!("{which} stands {by:.3} mm {side} sheet '{name}'"),
                        format!(
                            "the sheet is {:.3} mm thick and the model {:.3} mm tall",
                            a.size[2],
                            high - low
                        ),
                    ));
                }
            }
        }
        if !outside {
            out.push(finding(
                Level::Pass,
                "CC110",
                format!("every model on sheet '{name}' stands within its thickness"),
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
                    "sheet '{name}' holds {}, which this setup neither machines nor checks",
                    quoted(unlisted.iter().copied())
                ),
                "their programs are another setup's, or none".into(),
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
                "layout '{}' holds {}, which this setup neither machines nor checks",
                layout.name,
                quoted(unlisted.iter().copied())
            ),
            "they stand as stock: their programs are another setup's, or none".into(),
        ));
    }
    out
}

fn operation_findings(
    op: &OperationResult,
    tool: Option<&EffectiveTool>,
    cutter: &DropCutter<'_>,
    tolerance: f64,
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
            "no unresolved links".into(),
            String::new(),
        ),
        Some(&i) => finding(
            Level::Fail,
            "CC101",
            format!(
                "{} unresolved link(s): the path is not machinable",
                links.len()
            ),
            String::new(),
        )
        .at(i),
    });

    // CC102: the cutter dropped along every rapid, onto the part itself.
    match tool {
        Some(tool) => out.push(rapids_through_part(path, start, tool, cutter, tolerance)),
        None => out.push(finding(
            Level::Fail,
            "CC102",
            "the operation's tool could not be built, so its rapids cannot be checked".into(),
            String::new(),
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
            "plunges and retracts are vertical".into(),
            String::new(),
        ),
        Some(&i) => finding(
            Level::Fail,
            "CC103",
            format!(
                "{} plunge or retract move(s) travel sideways",
                sideways.len()
            ),
            "drags the cutter through the wall it just cut".into(),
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
            "feed rates are consistent with move roles".into(),
            String::new(),
        ),
        Some(&i) => finding(
            Level::Fail,
            "CC104",
            format!(
                "{} move(s) with a feed that does not suit their role",
                bad_feed.len()
            ),
            "a feeding move without a feed, or a rapid with one".into(),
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
            "no cutting descent plunges past the allowance".into(),
            format!("{allowance:.2} mm allowed"),
        ),
        Some(d) => finding(
            Level::Fail,
            "CC105",
            format!(
                "a steep cutting descent of {:.2} mm exceeds the {allowance:.2} mm \
                 allowance",
                d.depth
            ),
            "a plunge at cutting feed breaks cutters".into(),
        )
        .at(d.last),
    });

    // CC106: the simulator's own verdict, which needs the stock as it
    // stood; and the program's first and last moves, gone across from and to
    // anywhere at their height, no lower than the highest of it.
    out.push(rapids_kept_out(op, tolerance));

    // CC108: the rest of the tool, its shank and its holder or the spindle's
    // nose, against the material as it stood ([decision 0021]).
    let held = op.assembly.as_ref().is_some_and(Assembly::is_held);
    let (what, were) = if held {
        ("the shank and holder", "were")
    } else {
        ("the shank", "was")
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
                        "; it needs {needed:.1} mm out of the holder, not {:.1}",
                        a.stickout
                    )
                })
                .unwrap_or_default();
            finding(
                Level::Fail,
                "CC108",
                format!(
                    "simulator: the tool's {} meets the stock on {} move(s)",
                    c.piece.name(),
                    op.contacts.len()
                ),
                format!("{:.2} mm deep{needs}", c.depth),
            )
            .at(first.at)
        }
        _ => finding(
            Level::Pass,
            "CC108",
            format!("simulator: {what} met no stock"),
            String::new(),
        ),
    });
    // CC216: what that was checked with that the tool does not say.
    if let Some(a) = op.assembly.as_ref().filter(|a| !a.assumed.is_empty()) {
        out.push(finding(
            Level::Note,
            "CC216",
            format!(
                "{what} {were} checked with an assumed {}",
                a.assumed.join(", ")
            ),
            "give them in the tool, measured".into(),
        ));
    }
    // CC217: nothing holding the tool to check.
    if op.assembly.is_some() && !held {
        out.push(finding(
            Level::Note,
            "CC217",
            "no holder or spindle nose to check: only the shank was".into(),
            "give the tool a holder, or its machine a spindle nose".into(),
        ));
    }

    // Advisories.
    match &op.detail {
        StrategyDetail::Parallel(r) => sampling(r, &mut out),
        StrategyDetail::Scallop(r) => {
            sampling(&r.sweep, &mut out);
            finished(op, r.passes, NOTHING_IN_SLOPES, &mut out);
            coarsened(op, r.coarsened, r.pitch, &mut out);
            ground_faults(op, &r.faults, &mut out);
            if r.unreached > 0 {
                out.push(finding(
                    Level::Warn,
                    "CC212",
                    format!("{} point(s) not reached from the boundary", r.unreached),
                    "and not finished".into(),
                ));
            }
        }
        StrategyDetail::Contour(r) => {
            finished(
                op,
                r.passes,
                "no wall within the boundary, the heights and the slopes asked for",
                &mut out,
            );
            if r.unpulled > 0 {
                out.push(finding(
                    Level::Note,
                    "CC215",
                    format!("{} contour point(s) not pulled onto the part", r.unpulled),
                    "left where the tool's reach put them, clear of it and within the tolerance"
                        .into(),
                ));
            }
        }
        StrategyDetail::Ramp(r) => {
            finished(
                op,
                r.passes,
                "no wall within the boundary, the heights and the slopes asked for",
                &mut out,
            );
            if r.unpulled > 0 {
                out.push(finding(
                    Level::Note,
                    "CC215",
                    format!("{} ramp point(s) not pulled onto the part", r.unpulled),
                    "left on the ring they were pulled from, clear of the part".into(),
                ));
            }
        }
        StrategyDetail::Pencil(r) => {
            sampling(&r.sweep, &mut out);
            finished(
                op,
                r.passes,
                "the tool touches the part in two places nowhere within the boundary at the \
                 bitangency angle",
                &mut out,
            );
            coarsened(op, r.coarsened, r.pitch, &mut out);
        }
        StrategyDetail::Spiral3d(r) => {
            sampling(&r.sweep, &mut out);
            finished(op, r.passes, "nothing within the boundary", &mut out);
            coarsened(op, r.coarsened, r.pitch, &mut out);
            ground_faults(op, &r.faults, &mut out);
            spiral_3d(op, r, None, &mut out);
        }
        StrategyDetail::GrainFinish(r) => grain_finish(op, r, &mut out),
        StrategyDetail::Flat(r) => finished(
            op,
            r.passes,
            if r.flats == 0 {
                "the part has no flat face it machines between the top and the bottom"
            } else {
                "no flat within the boundary has room for the tool"
            },
            &mut out,
        ),
        StrategyDetail::Project(r) => {
            sampling(&r.sweep, &mut out);
            finished(
                op,
                r.passes,
                "no picked curve passes over the part within the boundary and slopes",
                &mut out,
            );
        }
        StrategyDetail::Morph(r) => {
            sampling(&r.cut.sweep, &mut out);
            finished(
                op,
                r.cut.passes,
                "no pass between the picked curves passes over the part within the boundary and \
                 slopes",
                &mut out,
            );
        }
        StrategyDetail::Spiral(r) | StrategyDetail::Radial(r) => {
            sampling(&r.sweep, &mut out);
            finished(op, r.passes, NOTHING_IN_SLOPES, &mut out);
        }
        StrategyDetail::MorphedSpiral(r) => {
            sampling(&r.cut.sweep, &mut out);
            finished(op, r.cut.passes, NOTHING_IN_SLOPES, &mut out);
            coarsened(op, r.pattern.coarsened, 0.0, &mut out);
            if r.pattern.uneven() {
                out.push(finding(
                    Level::Warn,
                    "CC213",
                    format!(
                        "morphed spiral's laps up to {:.3} mm apart",
                        r.pattern.widest
                    ),
                    "more than the stepover: the boundary is too far from its centre in \
                     places for a spiral to reach evenly"
                        .into(),
                ));
            }
            if r.pattern.in_rings > 0 {
                out.push(finding(
                    Level::Note,
                    "CC214",
                    format!(
                        "{} piece(s) of a morphed spiral cut in rings",
                        r.pattern.in_rings
                    ),
                    "too concave for one spiral from its boundary to its centre".into(),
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
                        "{} stretch(es) of a chamfer lifted to keep its clearance",
                        r.lifted
                    ),
                    "the chamfer is narrower there: a smaller chamfer clearance, or a \
                     smaller tool, would cut it"
                        .into(),
                ));
            }
        }
        StrategyDetail::Engrave(r) => {
            if let Some(([x, y], deep)) = r.into_part {
                out.push(finding(
                    Level::Warn,
                    "CC223",
                    format!("an engraving cuts {deep:.3} mm into the part at X{x:.3} Y{y:.3}"),
                    "the shape is sunk less deep in the model than the V goes, or nothing is \
                     sunk there: sink it deeper, or engrave less deep"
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
                    format!("{} area(s) left: no room to go down into them", r.no_room),
                    "a smaller helix, or a smaller tool, would reach them".into(),
                ));
            }
            out.extend(adaptive_bound(r));
            out.extend(adaptive_guards(r));
            out.extend(adaptive_leftovers(r));
        }
        StrategyDetail::Profile(r) | StrategyDetail::Pocket(r) | StrategyDetail::Face(r) => {
            if r.too_shallow > 0 {
                out.push(finding(
                    Level::Warn,
                    "CC207",
                    format!(
                        "{} area(s) not cut: the floor is not below the top",
                        r.too_shallow
                    ),
                    "set the bottom lower, or the top higher".into(),
                ));
            }
        }
        // A hole the tool does not fit is among the run's own warnings.
        StrategyDetail::Drill(_) => {}
        StrategyDetail::Bore(r) | StrategyDetail::Circular(r) => {
            if r.dropped > 0 {
                out.push(finding(
                    Level::Note,
                    "CC222",
                    format!(
                        "{} pass(es) past the middle of a hole left out",
                        r.dropped
                    ),
                    "a pass would be past the hole's middle, so it is not cut: fewer stepovers, or narrower ones, would keep them"
                        .into(),
                ));
            }
            if r.cores > 0 {
                out.push(finding(
                    Level::Warn,
                    "CC218",
                    format!(
                        "{} hole(s) left with a core standing in the middle",
                        r.cores
                    ),
                    format!(
                        "up to {:.2} mm across: more stepovers, or wider ones, would cut it; \
                         through a hole, it comes loose",
                        r.widest_core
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
                        "a thread's lead goes {deep:.3} mm below the floor of the hole at \
                         X{x:.3} Y{y:.3}"
                    ),
                    "its helical lead continues the thread below the hole's bottom: set the \
                     Bottom that much higher, or level the leads"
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
                        "{} slot(s) wider than the tool: their walls are left",
                        r.narrower
                    ),
                    format!(
                        "up to {:.2} mm on each wall: finish \
                         them with a 2D contour, or use a tool as wide as the slot",
                        r.most_left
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
                        "{} stretch(es) of a trace steeper than its maximum angle left out",
                        r.steep
                    ),
                    "raise the maximum angle to follow them".into(),
                ));
            }
        }
    }
    if op.links.suspicious_plunges > 0 {
        out.push(finding(
            Level::Warn,
            "CC202",
            format!(
                "{} plunge(s) do not start above the surface",
                op.links.suspicious_plunges
            ),
            String::new(),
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
fn rapids_kept_out(op: &OperationResult, tolerance: f64) -> Finding {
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
                    "it comes and goes at Z{z:.3} or higher, over the stock's top at Z{top:.3} \
                     as it stood"
                ))
            });
            finding(
                Level::Pass,
                "CC106",
                "simulator: no rapid touched the stock".into(),
                over.unwrap_or_default(),
            )
        } else {
            finding(
                Level::Fail,
                "CC106",
                format!("simulator: {contacts} rapid(s) pass through the stock"),
                format!("deepest {:.2} mm", op.sim.deepest_rapid_contact_mm),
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
        format!("; and {contacts} rapid(s) pass through the stock")
    } else {
        String::new()
    };
    finding(
        Level::Fail,
        "CC106",
        format!(
            "the program {how} at Z{z:.3}, under the stock's top at Z{top:.3}, where it goes \
             across from or to wherever the machine is{and}"
        ),
        format!("deepest {deepest:.2} mm into the stock"),
    )
    .at(at)
}

/// CC102. The cutter, lowered onto the part at points along each rapid, must sit
/// at or below the rapid.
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
    tolerance: f64,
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
            "no rapid passes through the part".into(),
            format!(
                "cutter ⌀{:.2} mm lowered every {spacing:.2} mm along each rapid",
                2.0 * r
            ),
        )
    } else {
        Finding {
            at_move: first,
            ..finding(
                Level::Fail,
                "CC102",
                format!("{hits} rapid(s) pass through the part"),
                format!("deepest {deepest:.2} mm under the cutter"),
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
fn clearances_kept(
    job: &Job,
    spec: &Operation,
    op: &OperationResult,
    (prepared, bodies): (&Prepared, &Bodies<'_>),
) -> Finding {
    let cannot = |why: String| {
        finding(
            Level::Fail,
            "CC111",
            "the faces avoided could not be found again, so their clearances cannot be checked"
                .into(),
            why,
        )
    };
    let surfaces = match part_surfaces(job, spec, prepared, bodies) {
        Ok(surfaces) => surfaces,
        Err(e) => return cannot(e.to_string()),
    };
    let seat = match cutting_tool(job, spec).and_then(|t| Ok(surfaces.under(&t)?)) {
        Ok(seat) => seat,
        Err(e) => return cannot(e.to_string()),
    };
    // What it was held to, as its run resolved it.
    let Some(slack) = op
        .resolved
        .as_ref()
        .map(|r| r.total_tolerance(job.tolerance))
    else {
        return cannot("it was not run with a tool".into());
    };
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
            "the tool keeps every avoided face's clearance".into(),
            format!(
                "cutter ⌀{:.2} mm lowered every {spacing:.2} mm along each move",
                2.0 * r
            ),
        )
    } else {
        Finding {
            at_move: first,
            ..finding(
                Level::Fail,
                "CC111",
                format!("the tool comes within an avoided surface's clearance on {hits} move(s)"),
                format!("deepest {deepest:.3} mm inside it"),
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
    job: &Job,
    spec: &Operation,
    op: &OperationResult,
    meant: Result<&MeantPart<'_>, &RunError>,
    (prepared, bodies): (&Prepared, &Bodies<'_>),
) -> Vec<Finding> {
    let cannot = |why: String| {
        vec![finding(
            Level::Fail,
            "CC112",
            "the part could not be dropped onto, so the program cannot be checked against it"
                .into(),
            why,
        )]
    };
    let meant = match meant {
        Ok(meant) => meant,
        Err(e) => return cannot(e.to_string()),
    };
    let found = match gouges(job, spec, op, meant, (prepared, bodies)) {
        Ok(found) => found,
        Err(e) => return cannot(e.to_string()),
    };
    let Gouges {
        into_part,
        into_left,
        slack,
    } = found;
    let mut out = Vec::new();
    let r = job.tool_for(spec).map_or(0.0, |t| t.diameter / 2.0);
    out.push(if into_part.found() {
        let mut detail = incursion_detail(&into_part, slack);
        if let Some(why) = wider_than_a_hole(op, r, job.tolerance) {
            detail = format!("{why}; {detail}");
        }
        located(
            finding(
                Level::Fail,
                "CC112",
                format!(
                    "the tool cuts into the part on {} move(s)",
                    thousands(into_part.moves)
                ),
                detail,
            ),
            &into_part,
        )
    } else {
        finding(
            Level::Pass,
            "CC112",
            "the tool keeps out of the part".into(),
            format!(
                "cutter ⌀{:.2} mm shown clear along each move to {slack:.3} mm, {} triangle tests",
                2.0 * r,
                thousands(into_part.tests)
            ),
        )
    });
    if let Some(left) = into_left.filter(Incursion::found) {
        out.push(located(
            finding(
                Level::Warn,
                "CC226",
                format!(
                    "the tool cuts into the stock it was to leave on {} move(s)",
                    thousands(left.moves)
                ),
                incursion_detail(&left, slack),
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
fn incursion_detail(i: &Incursion, slack: f64) -> String {
    let at = i.first.map_or(String::new(), |(_, p)| {
        format!(", first at X{:.3} Y{:.3} Z{:.3}", p.x, p.y, p.z)
    });
    format!(
        "deepest {:.3} mm in past the {slack:.3} mm tolerance, sideways or down, and {:.3} mm \
         too low to clear it straight up{at}",
        i.all_round, i.deepest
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
        .then_some("the tool is wider than the hole")
}

/// `n` with its thousands grouped by commas: `18,000`.
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Roughing that found nothing to clear.
fn nothing_to_clear() -> Finding {
    finding(
        Level::Warn,
        "CC205",
        "roughing found nothing to clear".into(),
        "the stock may already be below this operation's top".into(),
    )
}

/// Why a finishing pass over a pattern may find nothing: none of it within the
/// boundary and the slopes.
const NOTHING_IN_SLOPES: &str = "nothing within the boundary and the slopes asked for";

/// A finishing strategy's name as a finding says it.
fn said(op: &OperationResult) -> String {
    op.strategy.replace('-', " ")
}

/// A finishing pass that cut nothing, and `why`.
fn finished(op: &OperationResult, passes: u64, why: &str, out: &mut Vec<Finding>) {
    if passes == 0 {
        out.push(finding(
            Level::Warn,
            "CC209",
            format!("{} found nothing to finish", said(op)),
            why.into(),
        ));
    }
}

/// A field's grid coarsened to stay within its budget, to `pitch` if known.
fn coarsened(op: &OperationResult, coarsened: bool, pitch: f64, out: &mut Vec<Finding>) {
    if coarsened {
        out.push(finding(
            Level::Warn,
            "CC210",
            if pitch > 0.0 {
                format!("{}'s grid coarsened to {pitch:.3} mm", said(op))
            } else {
                format!("{}'s grid coarsened", said(op))
            },
            "to stay within its budget: the passes are placed less exactly; keep it to \
             a boundary"
                .into(),
        ));
    }
}

/// What went wrong building the surface of places the tool's tip can be and
/// cutting the ground a finish runs over from it: prisms left out, a hole in
/// it (CC232); places where the ground ends found only to the bound of their
/// search (CC233).
fn ground_faults(op: &OperationResult, f: &GroundFaults, out: &mut Vec<Finding>) {
    if let Some((summary, detail)) = f.left_out() {
        out.push(finding(
            Level::Warn,
            "CC232",
            format!("{}: {summary}", said(op)),
            detail,
        ));
    }
    if f.halvings_bounded > 0 {
        out.push(finding(
            Level::Note,
            "CC233",
            format!(
                "{} place(s) where {}'s ground ends found only to its search's bound",
                f.halvings_bounded,
                said(op)
            ),
            "each is a place the tool is held as the ground asks, and may stop short of where \
             the hold changes"
                .into(),
        ));
    }
}

/// What each of a 3D spiral's spirals found that is not the one even spiral
/// it was asked for: sharp turns where it crosses an edge of the part
/// (CC227), at the sharpest's move; turns farther apart than the stepover
/// (CC228); pieces of its turns left off it (CC229) and its going back round
/// its middle (CC231), each at the move nearest the first and saying where
/// that is; the pieces the check of its moves broke it into (CC230); and its
/// searches stopped at their bound (CC234, CC235). Where the operation has
/// more than one spiral, each finding says which: "spiral k of n", after
/// `whose`, the steep ring a grain finish's spirals are of.
fn spiral_3d(
    op: &OperationResult,
    r: &Spiral3dReport,
    whose: Option<&str>,
    out: &mut Vec<Finding>,
) {
    for (name, s) in r.named() {
        let named = match (whose, name) {
            (Some(w), Some(n)) => format!("{w}, {n}: "),
            (Some(w), None) => format!("{w}: "),
            (None, Some(n)) => format!("{n}: "),
            (None, None) => String::new(),
        };
        for said in s.said(r.stepover) {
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
        if s.steps_bounded > 0 {
            out.push(finding(
                Level::Note,
                "CC234",
                format!(
                    "{named}{} step(s) between a 3D spiral's turns found only to their search's \
                     bound",
                    s.steps_bounded
                ),
                "each is within the stepover and closer than it need be: more turns than needed"
                    .into(),
            ));
        }
        if s.flips_bounded > 0 {
            out.push(finding(
                Level::Note,
                "CC235",
                format!(
                    "{named}{} band(s) of a 3D spiral blended before every edge was flipped to \
                     Delaunay",
                    s.flips_bounded
                ),
                "the flips stopped at their bound; the blend was still counted for false peaks, \
                 and none was found"
                    .into(),
            ));
        }
    }
}

/// What a grain finish found: where it refused, that alone, the stock giving
/// no grain (CC113) or steep ground no ring (CC114), and it cut nothing;
/// else its lines' sampling, and each ring's as a 3D spiral's.
fn grain_finish(op: &OperationResult, r: &GrainFinishReport, out: &mut Vec<Finding>) {
    if let Some(refused) = &r.refused {
        let code = match refused {
            Refused::NoGrain | Refused::GrainDiffers => "CC113",
            Refused::NotRing { .. } => "CC114",
        };
        out.push(finding(
            Level::Fail,
            code,
            format!("{} refused, and cut nothing", said(op)),
            refused.to_string(),
        ));
        return;
    }
    sampling(&r.lines, out);
    finished(op, r.passes, "nothing within the boundary", out);
    let rings = r.rings.len();
    for (k, ring) in r.rings.iter().enumerate() {
        sampling(&ring.sweep, out);
        coarsened(op, ring.coarsened, ring.pitch, out);
        ground_faults(op, &ring.faults, out);
        let whose = (rings > 1).then(|| format!("steep ring {}", k + 1));
        spiral_3d(op, ring, whose.as_deref(), out);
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
            format!("{} span(s) hit the refinement limit", r.refinement_limited),
            "the path is coarser than the requested tolerance".into(),
        ));
    }
    if r.discontinuities > 0 {
        out.push(finding(
            Level::Note,
            "CC203",
            format!(
                "{} span(s) stopped at a surface discontinuity",
                r.discontinuities
            ),
            "expected wherever the part has vertical walls".into(),
        ));
    }
    if r.wall_breaks > 0 {
        out.push(finding(
            Level::Note,
            "CC204",
            format!(
                "{} pass(es) broken at a wall or a steep face",
                r.wall_breaks
            ),
            "each a plunge turned into a retract and a controlled re-entry".into(),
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
    use camcraft_core::strategy::spiral_3d::SpiralFound;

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
        let said = |limit: f64| leftover(&verify, &places, limit).unwrap().message;
        assert_eq!(
            said(1.0),
            "stock left more than 1 mm above the part in 1 place(s), 3.0 mm² in all, up to \
             0.40 mm"
        );
        assert!(said(0.1).starts_with("stock left more than 0.1 mm above"));
        assert!(said(0.16).starts_with("stock left more than 0.16 mm above"));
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
        assert!(off.message.contains("2 piece(s)"), "{off:?}");
        assert!(off.message.contains("X1.250 Y-2.500 Z3.000"), "{off:?}");
        assert!(back.message.contains("3 place(s)"), "{back:?}");
        assert!(back.message.contains("X-4.000 Y6.125 Z0.500"), "{back:?}");
        assert!(off.at_move.is_some() && back.at_move.is_some());
        // One spiral is not named.
        assert!(!off.message.contains("spiral 1 of"), "{off:?}");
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
            back[0].message.starts_with("spiral 2 of 2: "),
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
        use camcraft_core::path::toolpath::Toolpath;
        use camcraft_core::setup::PlacedFixture;
        use camcraft_geom::synthetic::cuboid;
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
        assert!(tall.detail.starts_with("it starts at"), "{tall:?}");
        assert!(tall.message.contains("2 move(s)"), "{tall:?}");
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
        assert!(on.message.ends_with("first that of 'clamp'"), "{on:?}");
        assert!(on.detail.contains("clearance of 'clamp' at X"), "{on:?}");
        assert!(on.at_move.is_some_and(|i| i > 0), "{on:?}");
    }

    /// A clamp 20 mm taller than the stock, 5 mm clear, beside it: the run
    /// comes to the first cut and leaves the last no lower than its top and
    /// clearance, higher than the operation's clearance height, which a
    /// drilling cycle would cross at too, and the program it makes passes
    /// every check, CC117 among them.
    #[test]
    fn a_run_comes_and_goes_over_a_clamp_and_passes() {
        use camcraft_core::job::{FixtureDef, FixturePlace, FixtureShape, Height, HeightRef};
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
        let ran = crate::test_support::run_reading_chips(&job, &models);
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
        let kept = rapids_kept_out(&op, 0.05);
        assert_eq!(kept.level, Level::Pass, "{kept:?}");
        let moves = op.path.moves();
        let (first, last) = (moves[0].to.z, moves.last().unwrap().to.z);
        assert!(
            kept.detail.starts_with(&format!(
                "it comes and goes at Z{:.3} or higher",
                first.min(last)
            )),
            "{kept:?}"
        );
        op.stood_z = Some(first.max(last) + 10.0);
        let low = rapids_kept_out(&op, 0.05);
        assert_eq!(low.level, Level::Fail, "{low:?}");
        assert_eq!(low.at_move, Some(0));
        assert!(
            low.message
                .starts_with(&format!("the program starts and ends at Z{first:.3}")),
            "{low:?}"
        );
        assert_eq!(
            low.detail,
            format!(
                "deepest {:.2} mm into the stock",
                first.max(last) + 10.0 - first.min(last)
            )
        );
        // Gone up out of it at the end, only its start is under it.
        let end = moves.last().unwrap().to;
        std::sync::Arc::make_mut(&mut op.path)
            .rapid_to(end + glam::dvec3(0.0, 0.0, 20.0))
            .unwrap();
        let start = rapids_kept_out(&op, 0.05);
        assert!(
            start.message.starts_with("the program starts at Z"),
            "{start:?}"
        );
    }

    /// Each failure the checks exist for is found, and found at its move, from the
    /// path alone: the engine's own reports still say all is well.
    #[test]
    fn the_checks_find_what_is_wrong_with_a_path() {
        use camcraft_core::path::toolpath::MoveRole;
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
        use camcraft_core::job::{FeatureRef, SurfaceAction, SurfaceGroup};
        use camcraft_core::path::toolpath::MoveRole;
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
        use camcraft_core::path::toolpath::MoveRole;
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

    /// What adaptive clearing left no thicker than the stock to leave is
    /// told apart in CC248 and not counted as left; a level that ended on a
    /// bound fails the checks (CC115), saying how much it left and where.
    #[test]
    fn a_level_ended_on_a_bound_fails_and_stock_thin_pieces_are_told_apart() {
        use camcraft_core::strategy::adaptive::{AdaptiveReport, LeftWhy, Leftover};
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
        assert!(thin[0].message.starts_with("nothing"), "{thin:?}");
        assert!(thin[0].detail.contains("3 piece(s), 0.25 mm²"), "{thin:?}");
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

    #[test]
    fn thousands_are_grouped() {
        assert_eq!(thousands(18000), "18,000");
        assert_eq!(thousands(900), "900");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }
}
