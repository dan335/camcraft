//! What cutting a metal asks of the machine's spindle and of the tool
//! ([decision 0083]): a line of the run's report for each operation, and
//! three notes, never failures, as the owner decided for every load finding.
//!
//! - **CC251**: the cut asks more torque than the spindle has at its speed,
//!   where the machine says its power.
//! - **CC252**: the tool bends more at its tip than a limit: camcraft's own
//!   figure for a pass that leaves stock for a later one, the job's
//!   tolerance for one that does not ([`bend_limit`]).
//! - **CC253**: the surface speed is outside what a tool of its material
//!   wants in the metal.
//!
//! Wood, a board, a plastic and a stock that does not say are given none of
//! this: a job that is not of metal reads and is checked as before.
//!
//! [decision 0083]: ../../../docs/decisions/0083-metals.md

use std::f64::consts::PI;

use camcraft_core::job::{Job, Machine, Material, Operation, ToolKind, ToolMaterial};
use camcraft_core::load::metal::Metal;
use camcraft_core::load::power::{Power, bend_limit};
use camcraft_core::run::OperationResult;
use glam::DVec3;

use crate::checks::{Finding, Level};
use crate::chips::Worked;
use crate::timing::minutes;

/// A time, as a note says it: seconds under a minute, else minutes.
fn span(seconds: f64) -> String {
    if seconds < 60.0 {
        format!("{seconds:.1} s")
    } else {
        minutes(seconds)
    }
}

/// A point, as a note says it.
fn at(p: DVec3) -> String {
    format!("X{:.3} Y{:.3} Z{:.3}", p.x, p.y, p.z)
}

/// What a stock is made of, as a note says it, a steel's grade said to be
/// taken where it is.
fn material(m: Material) -> String {
    if m.grade.is_none() && m.grade_taken().is_some() {
        format!("{}, taken as the stock does not say its grade", m.name())
    } else {
        m.name().to_string()
    }
}

/// At what speeds the figures are worked out, on `machine` where there is
/// one that says how it moves.
fn speeds(worked: &Worked, machine: Option<&str>) -> String {
    match machine {
        Some(name) if worked.planned.is_some() => {
            format!("at the speeds reached on machine '{name}'")
        }
        _ => "at the feeds asked".into(),
    }
}

/// The torque machine `def`'s spindle has at `rpm`, where it says its power.
pub fn spindle_torque(def: Option<&Machine>, rpm: u32) -> Option<f64> {
    def?.torque_at(f64::from(rpm))
}

/// How far operation `spec` of `job` may bend its tool at the tip, in
/// millimetres ([`bend_limit`]): a pass that leaves stock beside or below
/// the part, for a later one to take, or one that cuts to it, held to the
/// job's tolerance.
pub fn bend_limit_of(job: &Job, spec: Option<&Operation>) -> f64 {
    let leaves = spec.is_some_and(|s| {
        let leave = s.stock_to_leave();
        leave.radial > 0.0 || leave.axial > 0.0
    });
    bend_limit(leaves, job.tolerance)
}

/// The run's line for `op`'s power, `worked` out of it, where it cut a metal
/// and it could be worked out, on `machine` where the job says how it
/// moves, its spindle `def`.
pub(crate) fn line(
    op: &OperationResult,
    worked: &Worked,
    (machine, def): (Option<&str>, Option<&Machine>),
) -> Option<String> {
    let p = match worked.power.as_ref()? {
        Ok(p) => p,
        // The chips' line says why.
        Err(_) => return None,
    };
    let most = p.most?;
    let torque = p.torque(most.value);
    let share = spindle_torque(def, op.rpm)
        .map(|t| format!(", {:.0}% of the spindle's torque there", 100.0 * torque / t))
        .unwrap_or_default();
    // A machine that says its power with nothing to rate it at: said, as
    // nothing is held to it.
    let unrated = def
        .filter(|d| d.power.is_some() && d.torque_at(f64::from(op.rpm)).is_none())
        .map_or(String::new(), |_| {
            format!("; the machine {}", crate::presets::POWER_NO_SPEED)
        });
    let bend = p.most_bend.map_or(String::new(), |b| {
        format!(
            "; bends its tool up to {:.3} mm at {}",
            b.value,
            at(b.point)
        )
    });
    Some(format!(
        "{}: power {}: most {:.2} kW, {:.2} N·m at {} rev/min{share}, at {}; typical {:.2} kW{bend}{unrated}",
        op.name,
        speeds(worked, machine),
        most.value,
        torque,
        op.rpm,
        at(most.point),
        p.typical().unwrap_or(0.0)
    ))
}

/// What the checks note of what `op`, operation `spec` of `job`, asks of
/// spindle `def` of machine `name` and of its tool, `worked` out of it, on
/// `machine` where the job says how it moves: CC251, CC252 and CC253.
pub(crate) fn findings(
    job: &Job,
    spec: Option<&Operation>,
    op: &OperationResult,
    worked: &Worked,
    (machine, spindle): (Option<&str>, Option<(&str, &Machine)>),
) -> Vec<Finding> {
    let mut out = Vec::new();
    if let (Some(Ok(p)), Some(m)) = (&worked.power, worked.material) {
        if let Some((name, def)) = spindle
            && let Some(has) = spindle_torque(Some(def), op.rpm)
        {
            out.extend(torque(p, (name, has), m, speeds(worked, machine)));
        }
        out.extend(bent(p, bend_limit_of(job, spec), spec));
    }
    let tool = spec.and_then(|s| job.tool_for(s));
    if let (Some(m), Some(tool)) = (worked.material, tool) {
        out.extend(speed(m, tool, op.rpm, spindle));
    }
    out
}

/// CC251, where `p` asks more torque than spindle `name` has at its speed,
/// `has` N·m, cutting `m`, at `speeds`.
fn torque(p: &Power, (name, has): (&str, f64), m: Material, speeds: String) -> Option<Finding> {
    let most = p.most?;
    let asked = p.torque(most.value);
    if asked <= has {
        return None;
    }
    // The power the spindle has at its speed: the torque it has, turned.
    let power = has * PI * p.rpm / 30_000.0;
    Some(Finding {
        level: Level::Note,
        code: "CC251",
        message: format!(
            "asks up to {asked:.2} N·m of the spindle at {:.0} rev/min, more than the {has:.2} \
             N·m machine '{name}' has there, for {} of its {} in material; the most, {:.2} kW, \
             at {}",
            p.rpm,
            span(p.seconds_over(power)),
            span(p.seconds),
            most.value,
            at(most.point)
        ),
        detail: format!(
            "worked out {speeds} from {}'s cutting force, kc1 {:.0} N/mm² and mc {:.2}; there the \
             spindle is likely to slow or stall: a narrower or shallower cut, or a slower feed, \
             asks less",
            material(m),
            p.law.kc1,
            p.law.mc
        ),
        at_move: Some(most.at),
    })
}

/// CC252, where `p` bends its tool more than `limit` millimetres at its
/// tip, operation `spec` leaving stock for a later one or not.
fn bent(p: &Power, limit: f64, spec: Option<&Operation>) -> Option<Finding> {
    let most = p.most_bend.filter(|b| b.value > limit)?;
    let leaves = spec.is_some_and(|s| {
        let leave = s.stock_to_leave();
        leave.radial > 0.0 || leave.axial > 0.0
    });
    let what = if leaves {
        "camcraft holds a pass that leaves stock for a later one to"
    } else {
        "the job's tolerance, which a pass that cuts to the part is held to, is"
    };
    let b = p.beam;
    let out = if b.stickout_assumed {
        format!(
            "{:.1} mm out of its holder, taken as the tool does not say",
            b.stickout
        )
    } else {
        format!("{:.1} mm out of its holder", b.stickout)
    };
    let made = if b.material_assumed {
        format!("{}, taken as the tool does not say", b.material.name())
    } else {
        b.material.name().to_string()
    };
    Some(Finding {
        level: Level::Note,
        code: "CC252",
        message: format!(
            "bends its tool up to {:.3} mm at the tip, more than the {limit:.3} mm {what}, for \
             {} of its {} in material; the most at {}",
            most.value,
            span(p.seconds_bent_over(limit)),
            span(p.seconds),
            at(most.point)
        ),
        detail: format!(
            "the tool taken as a beam {out}, its fluted part {:.1} mm long a rod {:.2} mm \
             across, {made}, pushed at its tip by the mean force at its edge; less stick-out, a \
             shallower or narrower cut, or a slower feed bends it less. The limit is camcraft's \
             own: no published one was found",
            b.fluted, b.core
        ),
        at_move: Some(most.at),
    })
}

/// The speeds machine `def` turns at, as a note says them.
fn turns(def: &Machine) -> String {
    match (def.min_rpm, def.max_rpm) {
        (Some(least), Some(most)) => format!("{least} to {most} rev/min"),
        (None, Some(most)) => format!("{most} rev/min at most"),
        (Some(least), None) => format!("{least} rev/min at least"),
        (None, None) => String::new(),
    }
}

/// CC253, where `tool` turning at `rpm` cuts `m`, a metal, outside the
/// surface speed sources give a tool of its material there; on machine
/// `def` where the job names one, the spindle speeds that would be inside
/// it are the ones it turns at. A drill's speed is not a milling cutter's,
/// and is not held to it.
fn speed(
    m: Material,
    tool: &camcraft_core::job::ToolSpec,
    rpm: u32,
    def: Option<(&str, &Machine)>,
) -> Option<Finding> {
    let metal = Metal::of(m.kind, m.grade)?;
    let d = tool.diameter;
    if tool.kind == ToolKind::Drill || rpm == 0 || !d.is_finite() || d <= 0.0 {
        return None;
    }
    let made = tool.material.unwrap_or(ToolMaterial::Carbide);
    let (lo, hi) = metal.for_tool(made).speed?;
    let vc = PI * d * f64::from(rpm) / 1000.0;
    if vc >= lo && vc <= hi {
        return None;
    }
    // The spindle speeds the band asks of a tool this size, and of them
    // those the machine turns at.
    let rpm_at = |v: f64| v * 1000.0 / (PI * d);
    let (want_lo, want_hi) = (rpm_at(lo), rpm_at(hi));
    let (least, most) = def.map_or((0.0, f64::INFINITY), |(_, def)| {
        (
            def.min_rpm.map_or(0.0, f64::from),
            def.max_rpm.map_or(f64::INFINITY, f64::from),
        )
    });
    let (from, to) = (want_lo.max(least).ceil(), want_hi.min(most).floor());
    let way = if vc > hi { "faster" } else { "slower" };
    let tool_said = if tool.material.is_none() {
        format!("{} tool, taken as the tool does not say,", made.name())
    } else {
        format!("{} tool", made.name())
    };
    let fix = if from <= to {
        let on = def.map_or(String::new(), |(name, _)| format!(" on machine '{name}'"));
        format!("{from:.0} to {to:.0} rev/min{on} is inside it")
    } else if let Some((name, def)) = def {
        format!(
            "machine '{name}' cannot turn it inside it: the band asks {:.0} to {:.0} rev/min of \
             a {d:.2} mm tool, and it turns {}",
            want_lo.ceil(),
            want_hi.floor(),
            turns(def)
        )
    } else {
        format!(
            "no whole spindle speed is inside it: the band asks {want_lo:.1} to {want_hi:.1} \
             rev/min of a {d:.2} mm tool"
        )
    };
    Some(Finding {
        level: Level::Note,
        code: "CC253",
        message: format!(
            "turns its {d:.2} mm {tool_said} at {rpm} rev/min, {vc:.0} m/min at its edge, {way} \
             than the {lo:.0} to {hi:.0} m/min published sources give such a tool in {}; {fix}",
            material(m)
        ),
        detail: "the band runs from the least any published source gives to the most \
                 (decision 0083): turned faster, the edge heats and wears; turned slower, at the \
                 same chip, the tool is fed slower than it can be"
            .into(),
        at_move: None,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use std::sync::Arc;

    use camcraft_core::job::MaterialKind;

    use super::*;
    use crate::chips::Stock;
    use crate::test_support::{recheck_job, run_small, small_job};

    /// The small job's finishing pass, a 6 mm ball at 1200 mm/min, its tool
    /// given two flutes and its spindle `rpm`.
    fn small_op(rpm: u32) -> OperationResult {
        let mut op = run_small().result.operations[0].clone();
        Arc::make_mut(op.engagement.as_mut().unwrap()).flutes = Some(2);
        op.rpm = rpm;
        op
    }

    /// The small job, its stock `kind`, its tool two flutes and `stickout`
    /// out of its holder where given.
    fn job_of(kind: MaterialKind, stickout: Option<f64>) -> Job {
        let mut job = small_job();
        let name = job.setups[0].stocks[0].clone();
        let stock = job.stocks.iter_mut().find(|s| s.name == name).unwrap();
        stock.material = Some(Material::of(kind));
        let tool = job.setups[0].operations[0].tool.clone().unwrap();
        let tool = job.tools.get_mut(&tool).unwrap();
        tool.flutes = Some(2);
        tool.stickout = stickout;
        job
    }

    /// What `job`'s first operation, `op`, is noted for of CC251 to CC253,
    /// on spindle `def` where given.
    fn noted(job: &Job, op: &OperationResult, def: Option<&Machine>) -> Vec<Finding> {
        let stock = Stock::of(job, &job.setups[0], &Default::default());
        let worked = Worked::of(op, 0, None, &stock);
        let spec = job.setups[0].operations.first();
        findings(job, spec, op, &worked, (None, def.map(|d| ("mill", d))))
    }

    /// Codes, in order.
    fn codes(found: &[Finding]) -> Vec<&'static str> {
        found.iter().map(|f| f.code).collect()
    }

    /// The finding of `code` among `found`, if there is one.
    fn of<'a>(found: &'a [Finding], code: &str) -> Option<&'a Finding> {
        found.iter().find(|f| f.code == code)
    }

    /// A spindle of 2.5 kW from 5030 rev/min, turning 0 to 8000, as the first
    /// mill's: 4.75 N·m up to its rated speed.
    fn mill() -> Machine {
        Machine {
            min_rpm: Some(0),
            max_rpm: Some(8000),
            power: Some(2.5),
            rated_rpm: Some(5030),
            ..Machine::default()
        }
    }

    /// The small job's one pass, a finish over the whole block at a wood's
    /// feed, asks 2.56 N·m at most at 5000 rev/min in mild steel. A spindle
    /// of a hundredth of a kilowatt asked more torque than it has is noted,
    /// saying the most asked, what it has, and for how long; the same cut on
    /// the first mill's spindle, 4.75 N·m there, or on a machine that says
    /// nothing of its power, is not. The note never fails.
    #[test]
    fn a_cut_asking_more_torque_than_the_spindle_has_is_noted() {
        let job = job_of(MaterialKind::Steel, None);
        let op = small_op(5000);
        let weak = Machine {
            power: Some(0.01),
            ..mill()
        };
        let found = noted(&job, &op, Some(&weak));
        let f = of(&found, "CC251").unwrap();
        assert_eq!(f.level, Level::Note);
        // 0.01 kW at its rated 5030 rev/min: 0.01 · 30 000 / (π · 5030),
        // 0.019 N·m.
        assert!(
            f.message.starts_with("asks up to ")
                && f.message.contains(
                    " N·m of the spindle at 5000 rev/min, more than the 0.02 N·m machine 'mill' \
                     has there, for "
                )
                && f.message.contains(" in material; the most, "),
            "{}",
            f.message
        );
        assert!(
            f.detail.contains(
                "from mild steel, taken as the stock does not say its grade's cutting force, \
                 kc1 1600 N/mm² and mc 0.23"
            ),
            "{}",
            f.detail
        );
        assert!(f.at_move.is_some());
        let torque = |def: Option<&Machine>| of(&noted(&job, &op, def), "CC251").is_none();
        assert!(torque(Some(&mill())));
        let silent = Machine {
            power: None,
            ..mill()
        };
        assert!(torque(Some(&silent)) && torque(None));
    }

    /// A tool far out of its holder, 150 mm, bends more than the job's
    /// tolerance a finish is held to, and is noted with what to change; so
    /// does it as one that does not say is taken, three diameters out, 18 mm,
    /// 0.084 mm at most; 8 mm out it bends a fifth as far, and is not noted.
    #[test]
    fn a_tool_bent_past_its_limit_is_noted() {
        let op = small_op(5000);
        let long = job_of(MaterialKind::Steel, Some(150.0));
        let found = noted(&long, &op, None);
        assert_eq!(codes(&found), ["CC252"]);
        let f = &found[0];
        assert_eq!(f.level, Level::Note);
        assert!(
            f.message.starts_with("bends its tool up to ")
                && f.message.contains(
                    "mm at the tip, more than the 0.050 mm the job's tolerance, which a pass that \
                     cuts to the part is held to, is, for "
                ),
            "{}",
            f.message
        );
        assert!(
            f.detail.contains(
                "150.0 mm out of its holder, its fluted part 12.0 mm long a rod 4.20 mm across, \
                 carbide, taken as the tool does not say"
            ) && f
                .detail
                .contains("less stick-out, a shallower or narrower cut, or a slower feed")
                && f.detail.ends_with("no published one was found"),
            "{}",
            f.detail
        );
        let stock = Stock::of(&long, &long.setups[0], &Default::default());
        let worked = Worked::of(&op, 0, None, &stock);
        let p = worked.power.unwrap().unwrap();
        assert!(p.most_bend.unwrap().value > long.tolerance);
        assert!(!p.beam.stickout_assumed);
        let bent = |stickout| {
            of(
                &noted(&job_of(MaterialKind::Steel, stickout), &op, None),
                "CC252",
            )
            .is_some()
        };
        assert!(bent(None));
        assert!(!bent(Some(8.0)));
    }

    /// 18 000 rev/min turns a 6 mm carbide tool at 339 m/min, past the 168
    /// m/min the sources give in mild steel at most: the note says the band
    /// and the speeds inside it, 1592 to 8912 rev/min, or on the first mill
    /// the 1592 to 8000 it turns. A 1 mm tool in aluminium wants 32 150
    /// rev/min at least, which the mill cannot turn, and the note says so
    /// rather than advise a speed. A speed inside the band, wood, and a
    /// drill are not noted.
    #[test]
    fn a_surface_speed_outside_the_metals_band_is_noted() {
        let steel = job_of(MaterialKind::Steel, None);
        let op = small_op(18_000);
        let found = noted(&steel, &op, None);
        let f = of(&found, "CC253").unwrap();
        assert_eq!(
            f.message,
            "turns its 6.00 mm carbide tool, taken as the tool does not say, at 18000 rev/min, 339 \
             m/min at its edge, faster than the 30 to 168 m/min published sources give such a tool \
             in mild steel, taken as the stock does not say its grade; 1592 to 8912 rev/min is \
             inside it"
        );
        assert_eq!(f.level, Level::Note);
        let on_mill = noted(&steel, &op, Some(&mill()));
        let f = of(&on_mill, "CC253").unwrap();
        assert!(
            f.message
                .ends_with("1592 to 8000 rev/min on machine 'mill' is inside it"),
            "{}",
            f.message
        );
        // Inside the band, nothing.
        assert!(of(&noted(&steel, &small_op(5000), Some(&mill())), "CC253").is_none());
        // A tool too small for the mill to turn fast enough in aluminium.
        let mut tiny = job_of(MaterialKind::Aluminium, None);
        tiny.tools.values_mut().next().unwrap().diameter = 1.0;
        let found = noted(&tiny, &small_op(8000), Some(&mill()));
        let slow: Vec<_> = found.iter().filter(|f| f.code == "CC253").collect();
        assert!(
            slow[0].message.contains(
                "slower than the 101 to 701 m/min published sources give such a tool in \
                 aluminium; machine 'mill' cannot turn it inside it: the band asks 32150 to \
                 223135 rev/min of a 1.00 mm tool, and it turns 0 to 8000 rev/min"
            ),
            "{}",
            slow[0].message
        );
        // With no machine, a band too narrow to hold a whole rev/min is
        // still noted: HSS in pre-hardened alloy steel, 14 to 15 m/min, is
        // 11.1 to 11.9 rev/min for a 400 mm tool.
        let hard = Material {
            grade: Some(camcraft_core::job::Grade::AlloyPreHardened),
            ..Material::of(MaterialKind::Steel)
        };
        let wide = camcraft_core::job::ToolSpec {
            diameter: 400.0,
            material: Some(ToolMaterial::Hss),
            ..Default::default()
        };
        let f = speed(hard, &wide, 100, None).unwrap();
        assert!(
            f.message.ends_with(
                "no whole spindle speed is inside it: the band asks 11.1 to 11.9 rev/min of a \
                 400.00 mm tool"
            ),
            "{}",
            f.message
        );
        // Wood is given none of this, at any speed.
        let weak = Machine {
            power: Some(0.01),
            ..mill()
        };
        let wood = job_of(MaterialKind::Hardwood, Some(150.0));
        assert!(noted(&wood, &small_op(18_000), Some(&weak)).is_empty());
        // Nor is a drill held to a milling cutter's speed.
        let mut drill = job_of(MaterialKind::Steel, None);
        drill.tools.values_mut().next().unwrap().kind = ToolKind::Drill;
        assert!(!codes(&noted(&drill, &op, None)).contains(&"CC253"));
    }

    /// The checks of a run read them: the small job in steel, its tool not
    /// saying its flutes as the run read it, has no power worked out, and is
    /// noted only for its speed; as it is, in wood, nothing.
    #[test]
    fn the_checks_read_what_a_metal_asks() {
        let checked = |job: &Job| -> Vec<&'static str> {
            let checks = recheck_job(job, &run_small(), |_| {});
            let mut found: Vec<_> = checks
                .groups
                .iter()
                .flat_map(|g| &g.findings)
                .filter(|f| ["CC251", "CC252", "CC253"].contains(&f.code))
                .map(|f| f.code)
                .collect();
            found.sort_unstable();
            found
        };
        let mut steel = small_job();
        let name = steel.setups[0].stocks[0].clone();
        steel
            .stocks
            .iter_mut()
            .find(|s| s.name == name)
            .unwrap()
            .material = Some(Material::of(MaterialKind::Steel));
        assert_eq!(checked(&steel), ["CC253"]);
        assert!(checked(&small_job()).is_empty());
    }

    /// The run's line for an operation in a metal says the most power, its
    /// torque and its share of the spindle's, the typical power and the most
    /// bend; in wood there is none.
    #[test]
    fn the_report_says_the_power() {
        let job = job_of(MaterialKind::Steel, None);
        let op = small_op(5000);
        let stock = Stock::of(&job, &job.setups[0], &Default::default());
        let worked = Worked::of(&op, 0, None, &stock);
        let said = line(&op, &worked, (None, Some(&mill()))).unwrap();
        assert!(
            said.starts_with("finish: power at the feeds asked: most ")
                && said.contains(" N·m at 5000 rev/min, ")
                && said.contains("% of the spindle's torque there, at X")
                && said.contains("; typical ")
                && said.contains("; bends its tool up to "),
            "{said}"
        );
        // A machine that says its power with no speed to rate it at says
        // why it gives no share.
        let unrated = Machine {
            power: Some(2.2),
            ..Machine::default()
        };
        let said = line(&op, &worked, (None, Some(&unrated))).unwrap();
        assert!(
            !said.contains("% of the spindle's torque")
                && said.ends_with(
                    "; the machine says its power but not the speed it has it from, so nothing \
                     is held to its torque"
                ),
            "{said}"
        );
        let wood = job_of(MaterialKind::Hardwood, None);
        let stock = Stock::of(&wood, &wood.setups[0], &Default::default());
        assert_eq!(
            line(&op, &Worked::of(&op, 0, None, &stock), (None, None)),
            None
        );
    }
}
