//! What a run found, as one document a program can read: the command line's
//! `--json` (docs/command-line.md).
//!
//! The document is built from typed structs here, not by formatting text, so
//! the app or anything else that runs a job can give the same document. Every
//! length is in millimetres, every time in seconds and every volume in cubic
//! millimetres, whatever unit the job is written in; a key's name says its
//! unit where it has one (`_mm`, `_s`, `_mm3`). Points are in the setup's
//! frame, measured from its work zero, as its programs are.
//!
//! A key is never left out: a figure a run does not have is `null`, a list
//! with nothing in it is empty. A key added or taken away changes [`FORMAT`]
//! or is a decision recorded with the test that holds the keys
//! (`report/tests.rs`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use camcraft_engine::run::OperationResult;
use camcraft_geom::measure::{Corners, Measures};
use camcraft_job::{Job, NcProgram};
use camcraft_sim::stock::PackedStock;
use camcraft_toolpath::fixtures::Fixtures;
use camcraft_toolpath::load::sense::{Sense, seconds_of};
use camcraft_toolpath::load::{Chips, Unknown};
use camcraft_toolpath::path::toolpath::{MoveKind, MoveRole, Toolpath};

use crate::checks::chips::{self, Stock, Worked};
use crate::checks::{self, Level, power, sense, timing};
use crate::posting::compare::{Compared, Figures};
use crate::posting::fingerprint::Standing;
use crate::posting::on_disk::FileNow;
use crate::{Model, Program, Ran};

mod document;
pub use document::*;

/// `path` as a document says it: `/` between its parts on every system.
pub fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// `path` relative to `dir` where it is inside it, else as it is
/// ([`slashed`]): a file of a job's own is named from the job's folder, so no
/// folder of the computer it ran on is in the document.
pub fn shown(path: &Path, dir: &Path) -> String {
    let dir = if dir == Path::new(".") {
        Path::new("")
    } else {
        dir
    };
    match path.strip_prefix(dir) {
        Ok(rest) if !dir.as_os_str().is_empty() => slashed(rest),
        _ => slashed(path.strip_prefix(".").unwrap_or(path)),
    }
}

/// The post NC program `output` of `job` is written with, as the job gives
/// it, its machine's ([decision 0081]): the one place the document reads it
/// from. Empty where the job has no machine of its name, which a job that
/// was read never is.
///
/// [decision 0081]: ../../../../docs/decisions/0081-the-post-is-the-machines.md
pub fn post_of<'a>(job: &'a Job, output: &'a NcProgram) -> &'a str {
    job.post_of(output).unwrap_or_default()
}

/// Setup `index` of `job`'s run `ran`, `asked` for or run only for another
/// to start from.
pub fn setup_report(job: &Job, index: usize, ran: &Ran, asked: bool) -> SetupReport {
    // Its operations in the order cut (decision 0122).
    let cut = ran.result.as_cut(job);
    let job: &Job = &cut;
    let machine = ran.machine.as_deref();
    let fixtures = Fixtures::of(&ran.prepared.fixtures);
    // What the setup's stocks are, once for all its operations.
    let stock = job
        .setups
        .get(index)
        .map(|s| Stock::of(job, s, &ran.result.places, &ran.result.stocks))
        .unwrap_or_default();
    let operations: Vec<OperationReport> = ran
        .result
        .operations
        .iter()
        .enumerate()
        .map(|(i, op)| {
            operation_report(
                job,
                (index, machine),
                (i, op),
                (&stock, &fixtures, &ran.result.keyframes),
            )
        })
        .collect();
    let time = Time {
        asked_s: operations.iter().map(|o| o.time.asked_s).sum(),
        machine_s: timing::motion_of(job, machine)
            .map(|_| operations.iter().filter_map(|o| o.time.machine_s).sum()),
    };
    let (checks, counts) = checks_of(&ran.checks, ran);
    let r = &ran.result;
    let timings = timings_of(ran);
    SetupReport {
        setup: r.setup.clone(),
        machine: ran.machine.clone(),
        asked,
        passed: ran.passed(),
        started_from: r.started_from.clone(),
        stock: camcraft_geom::mesh::Aabb::union_all(&r.standing_blocks()).map(|b| Bounds {
            min: b.min.into(),
            max: b.max.into(),
        }),
        verified: Verified {
            columns: r.verify.compared,
            gouged: r.verify.gouged,
            deepest_gouge_mm: r.verify.deepest_gouge_mm,
            budget_mm: r.verify_budget,
            leftover: r.verify.leftover,
            tallest_leftover_mm: r.verify.tallest_leftover_mm,
        },
        time,
        counts,
        checks,
        warnings: ran.warnings.clone(),
        notes: ran.notes.clone(),
        threads: r.threads,
        timings,
        operations,
    }
}

/// What each stage of `ran` took, its operations in the order cut.
fn timings_of(ran: &Ran) -> Timings {
    let stages = |s: &[camcraft_geom::timer::StageTime]| -> Vec<StageTiming> {
        s.iter()
            .map(|s| StageTiming {
                stage: s.stage.clone(),
                wall_s: s.wall.map(|d| d.as_secs_f64()),
                count: s.started,
                thread_s: s.busy.map(|d| d.as_secs_f64()),
                pieces: s.pieces,
            })
            .collect()
    };
    let r = &ran.result;
    Timings {
        run: stages(&ran.timings.run),
        operations: r
            .operations
            .iter()
            .enumerate()
            .map(|(place, op)| {
                let listed = r.order.get(place).copied().unwrap_or(place);
                OperationTimings {
                    index: place,
                    name: op.name.clone(),
                    stages: ran
                        .timings
                        .operations
                        .get(listed)
                        .map_or_else(Vec::new, |s| stages(s)),
                }
            })
            .collect(),
    }
}

/// Every finding of `checks`, with where each is, and how many of each
/// level.
fn checks_of(checks: &checks::Checks, ran: &Ran) -> (Vec<Check>, Counts) {
    let mut counts = Counts::default();
    let mut out = Vec::new();
    for group in &checks.groups {
        let op = group.op.and_then(|i| ran.result.operations.get(i));
        for f in &group.findings {
            let level = match f.level {
                Level::Fail => {
                    counts.fail += 1;
                    CheckLevel::Fail
                }
                Level::Warn => {
                    counts.warning += 1;
                    CheckLevel::Warning
                }
                Level::Note => {
                    counts.note += 1;
                    CheckLevel::Note
                }
                Level::Pass => {
                    counts.pass += 1;
                    CheckLevel::Pass
                }
            };
            let at = f
                .at_move
                .zip(op)
                .and_then(|(k, op)| op.path.moves().get(k))
                .map(|m| m.to.into());
            out.push(Check {
                code: f.code.to_string(),
                level,
                message: f.message.clone(),
                detail: (!f.detail.is_empty()).then(|| f.detail.clone()),
                line: f.line(group),
                operation: op.map(|o| o.name.clone()),
                operation_index: group.op,
                at_move: f.at_move,
                at,
            });
        }
    }
    (out, counts)
}

/// Operation `i` of setup `setup` of `job`, generated for `machine`, as
/// `op` made it, from the setup's `stock` among its `fixtures`, the material
/// each operation left in `keyframes` ([`SetupResult::keyframes`]).
///
/// [`SetupResult::keyframes`]: camcraft_engine::run::SetupResult::keyframes
fn operation_report(
    job: &Job,
    (setup, machine): (usize, Option<&str>),
    (i, op): (usize, &OperationResult),
    (stock, fixtures, keyframes): (&Stock, &Fixtures, &[Arc<PackedStock>]),
) -> OperationReport {
    let spec = job.setups.get(setup).and_then(|s| s.operations.get(i));
    let tool = spec.and_then(|s| job.tool_for(s));
    let tool_name = spec.and_then(|s| s.tool.as_deref());
    let number = tool_name.and_then(|t| job.tool_number_on(machine, t));
    let motion = timing::motion_of(job, machine).map(|(_, m)| m);
    let worked = Worked::of(op, i, motion, stock);
    let path = &op.path;
    let time = Time {
        asked_s: worked.planned.as_ref().map_or_else(
            || seconds_of(path, None).iter().sum::<f64>() + chips::paused(op),
            |p| p.asked_seconds(),
        ),
        machine_s: worked.planned.as_ref().map(|p| p.seconds()),
    };
    let met = op.engagement.as_deref();
    let (fed, rapid, lowest) = lengths(path);
    let load = met.map(|met| {
        // A lift a fixture forced is not one that could have stayed down,
        // as CC243, the app and the proof count them.
        let sense = spec
            .and_then(|s| {
                let held = sense::held_over(job, s, op, fixtures);
                let surface = chips::surface_of(op, i, stock, keyframes);
                sense::sense_of(
                    op,
                    s,
                    worked.planned.as_ref(),
                    (held.as_ref(), surface.as_ref()),
                )
            })
            .unwrap_or_default();
        let total = time.machine_s.unwrap_or(time.asked_s);
        let (mut deepest, mut full_width, mut full_width_deepest) = (None::<f64>, 0.0, 0.0_f64);
        for (k, (from, m)) in path.steps().enumerate() {
            let read = met.met(k);
            if !read.engaged() {
                continue;
            }
            let depth = f64::from(read.depth);
            deepest = Some(deepest.map_or(depth, |d| d.max(depth)));
            if read.full_width() {
                full_width += from.map_or(0.0, |f| m.length(f));
                full_width_deepest = full_width_deepest.max(f64::from(read.full_width_depth));
            }
        }
        let power = match &worked.power {
            Some(Ok(p)) => Some(power_report(
                p,
                job.machine(machine),
                power::bend_limit_of(job, op.resolved.as_ref()),
            )),
            _ => None,
        };
        let (chips, no_chips) = match &worked.chips {
            Some(Ok(c)) => (
                Some(ChipsReport {
                    power,
                    ..chips_report(c)
                }),
                None,
            ),
            Some(Err(e)) => (None, Some(why(*e))),
            None => (None, Some("not read on this run".to_string())),
        };
        Load {
            in_material_s: sense.in_material,
            in_air_s: (total - sense.in_material).max(0.0),
            deepest_mm: deepest,
            full_width_mm: full_width,
            full_width_deepest_mm: full_width_deepest,
            chips,
            no_chips,
            sense: sense_report(&sense),
            // A finish's surfaces against the grain; roughing's are cut
            // again.
            grain: spec
                .filter(|s| !s.strategy.uses().clears)
                .and_then(|_| chips::grain_of(op, i, stock, keyframes))
                .map(|g| GrainReport {
                    eased: op.grain_eased.map(Into::into),
                    walls: op.detail.walls().map(Into::into),
                    ways: op.grain_ways.map(Into::into),
                    ..g.figures.into()
                }),
        }
    });
    OperationReport {
        index: i,
        name: op.name.clone(),
        strategy: op.strategy.to_string(),
        made: op.made.into(),
        tool: ToolReport {
            name: spec.and_then(|s| s.tool.clone()),
            kind: tool.map(|t| t.kind),
            diameter_mm: tool.map(|t| t.diameter),
            number: number.map_or(0, |n| n.number),
            number_from: number.map(|n| n.from),
            rpm: op.rpm,
            comment: crate::posting::post::called(tool_name.unwrap_or_default(), &op.tool_comment),
        },
        passes: op.passes,
        moves: path.len(),
        fed_mm: fed,
        rapid_mm: rapid,
        lifts: lifts(path),
        entries: entries(path, met),
        lowest_z_mm: lowest,
        clearance_z_mm: op.clearance_z,
        time,
        removed_mm3: op.sim.removed_mm3,
        rapid_contacts: op.sim.rapid_contacts,
        deepest_rapid_contact_mm: op.sim.deepest_rapid_contact_mm,
        steep_cut_descents: op.steep_cut_descents,
        deepest_cut_descent_mm: op.deepest_cut_descent_mm,
        links: LinksReport {
            stayed_down: op.links.stayed_down,
            ramps: op.links.ramps,
            helixes: op.links.helixes,
            leads_off_the_part: op.links.leads_off_the_part,
            leads_without_room: op.links.leads_without_room,
        },
        warnings: op.warnings.clone(),
        load,
    }
}

/// How far `path` feeds and goes at rapid, in millimetres, and the lowest
/// its tip goes.
fn lengths(path: &Toolpath) -> (f64, f64, Option<f64>) {
    let (mut fed, mut rapid, mut lowest) = (0.0, 0.0, None::<f64>);
    for (from, m) in path.steps() {
        let z = m.to.z;
        lowest = Some(lowest.map_or(z, |l| l.min(z)));
        let Some(from) = from else { continue };
        let length = m.length(from);
        if m.feed.is_some() {
            fed += length;
        } else {
            rapid += length;
        }
    }
    (fed, rapid, lowest)
}

/// How many times `path` lifts out: each run of retracts.
fn lifts(path: &Toolpath) -> usize {
    let mut count = 0;
    let mut lifting = false;
    for m in path.moves() {
        let now = m.role == MoveRole::Retract;
        if now && !lifting {
            count += 1;
        }
        lifting = now;
    }
    count
}

/// How `path` goes down: each run of ramps and plunges, down a helix where
/// any of it goes round, else down a ramp where any of it slopes, else
/// straight down; where `met` says what its tool met, only the runs that met
/// material.
fn entries(path: &Toolpath, met: Option<&camcraft_toolpath::load::Engagement>) -> Entries {
    let down = |role: MoveRole| matches!(role, MoveRole::Ramp | MoveRole::Plunge);
    let mut e = Entries::default();
    let moves = path.moves();
    let mut k = 0;
    while k < moves.len() {
        let run = moves.iter().skip(k).take_while(|m| down(m.role)).count();
        if run == 0 {
            k += 1;
            continue;
        }
        let these = moves.get(k..k + run).unwrap_or_default();
        let meets = met.is_none_or(|met| (k..k + run).any(|i| met.met(i).engaged()));
        if meets {
            if these.iter().any(|m| matches!(m.kind, MoveKind::Arc(_))) {
                e.helix += 1;
            } else if these.iter().any(|m| m.role == MoveRole::Ramp) {
                e.ramp += 1;
            } else {
                e.straight += 1;
            }
        }
        k += run;
    }
    e
}

/// Why an operation has no chips, in words.
fn why(unknown: Unknown) -> String {
    match unknown {
        Unknown::Flutes => "its tool does not say how many flutes it has".into(),
        Unknown::Spindle => "it has no spindle speed".into(),
        Unknown::Window(kind) => format!(
            "no chart of the chips a bit wants in {} was found",
            kind.name()
        ),
    }
}

fn chips_report(c: &Chips) -> ChipsReport {
    ChipsReport {
        material: c.window.kind.name().to_string(),
        assumed: c.assumed,
        grade: c.window.grade.map(|g| g.name().to_string()),
        grade_assumed: c.grade_assumed,
        tool: c.window.tool.map(|t| t.name().to_string()),
        tool_assumed: c.tool_assumed,
        diameter_mm: c.window.diameter,
        least_mm: c.window.least,
        most_mm: c.window.most,
        at_machine_speeds: c.machine,
        seconds: c.seconds.into(),
        length_mm: c.length.into(),
        largest_mm: c.largest.map(|p| p.value),
        largest_at: c.largest.map(|p| p.point.into()),
        power: None,
    }
}

/// What `p` asks, on machine `def`'s spindle where the job names one, its
/// tool held to bending `bend_limit` millimetres.
fn power_report(
    p: &camcraft_toolpath::load::power::Power,
    def: Option<&camcraft_job::Machine>,
    bend_limit: f64,
) -> PowerReport {
    let torque = p.most_torque();
    let spindle = def.and_then(|d| d.torque_at(p.rpm));
    PowerReport {
        kc1: p.law.kc1,
        mc: p.law.mc,
        worked_s: p.seconds,
        not_worked_s: p.unworked,
        most_kw: p.most.map(|m| m.value),
        most_at: p.most.map(|m| m.point.into()),
        typical_kw: p.typical(),
        most_torque_nm: torque,
        spindle_torque_nm: spindle,
        torque_share: spindle
            .filter(|s| *s > 0.0)
            .and_then(|s| torque.map(|t| t / s)),
        over_spindle_s: def
            .and_then(|d| d.power_at(p.rpm))
            .map(|has| p.seconds_over(has)),
        most_bend_mm: p.most_bend.map(|b| b.value),
        most_bend_at: p.most_bend.map(|b| b.point.into()),
        bend_limit_mm: bend_limit,
        over_bend_s: p.seconds_bent_over(bend_limit),
        stickout_mm: p.beam.stickout,
        stickout_assumed: p.beam.stickout_assumed,
    }
}

fn sense_report(s: &Sense) -> SenseReport {
    let [climb, conventional, both] = s.sides;
    SenseReport {
        entries: s.entries.len(),
        starved: s.starved().count(),
        air: ByKind::of(s.air.map(|(seconds, mm)| Span { seconds, mm })),
        above_s: s.entries.iter().map(|e| e.above_seconds).sum(),
        highest_above_mm: s
            .entries
            .iter()
            .map(|e| e.above)
            .fold(None, |m: Option<f64>, a| Some(m.map_or(a, |m| m.max(a)))),
        lifts: s.lifts.len(),
        needless_lifts: s.needless().count(),
        needless_s: s.needless_seconds,
        sides_s: Sides {
            climb,
            conventional,
            both,
        },
        sides_read: if s.at_surface { "surface" } else { "cut" },
        passes: s.passes,
        held: s.held,
        against: s.against.len(),
        turns: ByKind::of(s.turns),
        sharpest_turn_deg: s.sharpest.map(|(_, a)| a),
        slowing_s: s.slowing,
        deeper_than_half: Span {
            seconds: s.deeper_than_half.seconds,
            mm: s.deeper_than_half.length,
        },
        deeper_than_bit: Span {
            seconds: s.deeper_than_bit.seconds,
            mm: s.deeper_than_bit.length,
        },
        deepest_finish_mm: s.deepest.map(|(_, d)| d),
        in_material_s: s.in_material,
        entry_feed_s: s.entry_feed,
    }
}

/// NC program `output` of `job` as it is reported: kept to the setups it
/// writes that ran, `setups`; with the files of `written` that are its own,
/// and those of `removed`, files an earlier posting wrote that this one did
/// not, each named from `job_dir` ([`shown`]), or, where none were written,
/// `reason`; its post the `profile` it was written with where one was given
/// in place of its machine's; and where it stands, `stands`.
#[allow(clippy::too_many_arguments)]
pub fn program_report(
    job: &Job,
    output: &NcProgram,
    setups: Vec<String>,
    (written, removed): (&[Program], &[(String, PathBuf)]),
    job_dir: &Path,
    reason: Option<String>,
    profile: Option<&str>,
    stands: &Standing,
) -> ProgramReport {
    let files: Vec<FileReport> = written
        .iter()
        .filter(|p| p.output == output.name)
        .map(|p| file_report(p, job_dir))
        .collect();
    ProgramReport {
        name: output.name.clone(),
        post: profile.map_or_else(|| post_of(job, output).to_string(), str::to_string),
        machine: Some(output.machine.clone()),
        setups,
        written: reason.is_none(),
        reason,
        files,
        removed: removed
            .iter()
            .filter(|(o, _)| *o == output.name)
            .map(|(_, path)| shown(path, job_dir))
            .collect(),
        standing: Some(match stands {
            Standing::NotOutput => Stands::NotPosted,
            Standing::Current => Stands::Current,
            Standing::OutOfDate(_) => Stands::OutOfDate,
            Standing::NotKnown(_) => Stands::NotKnown,
            Standing::NotAsPosted(_) => Stands::NotAsPosted,
        }),
        not_as_posted: match stands {
            Standing::NotAsPosted(files) => files
                .iter()
                .map(|(path, now)| FileStanding {
                    path: shown(path, job_dir),
                    state: match now {
                        FileNow::Missing => FileState::Missing,
                        FileNow::Unreadable(_) => FileState::Unreadable,
                        FileNow::Changed | FileNow::AsWritten => FileState::Changed,
                    },
                })
                .collect(),
            _ => Vec::new(),
        },
    }
}

/// Program `p` as written, its path named from `job_dir` ([`shown`]).
pub fn file_report(p: &Program, job_dir: &Path) -> FileReport {
    FileReport {
        path: shown(&p.path, job_dir),
        setup: p.setup.clone(),
        operations: p.ops.clone(),
        profile: p.profile.clone(),
        lines: p.report.lines,
        motion_blocks: p.report.motion_blocks,
    }
}

/// One comparison, `c`, of an operation of setup `setup` at `tolerance`.
pub fn compared_report(setup: &str, c: &Compared, tolerance: f64) -> ComparedReport {
    let d = &c.difference;
    let side = |f: &Figures,
                cut: &camcraft_sim::stock::SimReport,
                verify: &camcraft_sim::stock::VerifyReport,
                removed: f64,
                left: f64| ComparedSide {
        moves: f.moves,
        arcs: f.arcs,
        fed_mm: f.fed,
        rapid_mm: f.rapid,
        feeding_s: f.feed_minutes * 60.0,
        plunges: f.plunges,
        lifts: f.lifts,
        lowest_z_mm: f.lowest,
        removed_mm3: removed,
        left_on_part_mm3: left,
        gouged: verify.gouged,
        deepest_gouge_mm: verify.deepest_gouge_mm,
        rapid_contacts: cut.rapid_contacts,
    };
    ComparedReport {
        setup: setup.to_string(),
        operation: c.op.clone(),
        tolerance_mm: tolerance,
        camcraft: side(&c.ours, &c.ours_cut, &c.ours_verify, d.removed.0, d.left.0),
        other: side(
            &c.theirs,
            &c.theirs_cut,
            &c.theirs_verify,
            d.removed.1,
            d.left.1,
        ),
        pitch_mm: d.pitch,
        columns_cut: d.cut,
        alike: d.agree,
        camcraft_lower: d.ours_lower.0,
        camcraft_lower_most_mm: d.ours_lower.1,
        other_lower: d.theirs_lower.0,
        other_lower_most_mm: d.theirs_lower.1,
        difference_mm: d.quantiles,
        map: d.map.clone(),
    }
}

/// `model`, named `name`, and what it measures, worked out now where it has
/// not been ([`Model::measures`]).
pub fn model_report(name: &str, model: &Model) -> ModelReport {
    ModelReport {
        model: name.to_string(),
        measures: model.measures().map(measures_report),
    }
}

fn measures_report(m: &Measures) -> MeasuresReport {
    let corners = |c: &Corners| CornersReport {
        smallest_radius_mm: c.smallest.map(|r| r.radius),
        smallest_at: c.smallest.map(|r| r.at.into()),
        smallest_count: c.smallest_count,
        round: c.rounds,
        sharp: c.sharp,
        sharp_at: c.sharp_at.map(Point::from),
    };
    MeasuresReport {
        exact: m.exact,
        wall_corners: corners(&m.walls),
        foot_corners: corners(&m.feet),
        hollows: CurvesReport {
            smallest_radius_mm: m.hollows.smallest.map(|r| r.radius),
            smallest_at: m.hollows.smallest.map(|r| r.at.into()),
            count: m.hollows.rounds,
        },
        holes: HolesReport {
            smallest_diameter_mm: m.holes.smallest.map(|h| h.diameter),
            smallest_at: m.holes.smallest.map(|h| h.at.into()),
            smallest_through: m.holes.smallest.map(|h| h.through),
            count: m.holes.count,
            through: m.holes.through,
        },
        pockets: PocketsReport {
            deepest_mm: m.deepest.map(|p| p.depth),
            width_mm: m.deepest.map(|p| p.width),
            deepest_at: m.deepest.map(|p| p.at.into()),
            count: m.pockets,
            pitch_mm: m.pitch,
        },
        below_top_mm: m.below_top,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
