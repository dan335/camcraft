//! The scorecard each adaptive clearing operation is judged by ([decision
//! 0069]): worked out where the run read what its tools met, two lines of
//! the run's report for each, and the columns of the proof measurement's
//! table. It decides nothing: no check reads it, and it moves no program.
//!
//! [decision 0069]: ../../../../docs/decisions/0069-what-adaptive-clearing-is-for.md

use camcraft_core::run::{Made, OperationResult, SetupResult, StrategyDetail, read_finely};
use camcraft_core::strategy::score::{CUTS, Inputs, Most, Scorecard, Target, WORKS};
use camcraft_geom::mesh::TriMesh;
use camcraft_job::say::Lengths;
use camcraft_job::{Job, Resolved};
use camcraft_toolpath::load::sense::seconds_of;
use camcraft_toolpath::load::skin::{self, Skin};
use camcraft_toolpath::path::toolpath::MoveRole;

use crate::checks::chips::Worked;
use crate::checks::timing::minutes;

/// One adaptive operation's scorecard: the operation, by its place in its
/// setup, and its card.
#[derive(Debug, Clone)]
pub struct Card {
    /// The operation, by its place in its setup.
    pub op: usize,
    /// Its scorecard.
    pub score: Scorecard,
}

/// The scorecard of each adaptive clearing operation of setup `index` of
/// `job`, as `result` ran it from `part`, with what was `worked` out of each
/// operation, where the run read what its tool met; reading it again on a
/// finer raster where its target asks one finer than the run's, if `fine`.
pub fn cards(
    job: &Job,
    index: usize,
    result: &SetupResult,
    part: &TriMesh,
    worked: &[Worked],
    fine: bool,
) -> Vec<Card> {
    if job.setups.get(index).is_none() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, op) in result.operations.iter().enumerate() {
        let (StrategyDetail::Adaptive(report) | StrategyDetail::Adaptive2d(report)) = &op.detail
        else {
            continue;
        };
        if matches!(op.made, Made::Skipped | Made::Disabled) {
            continue;
        }
        // What it asked, as its run used it.
        let (Some(met), Some(r)) = (op.engagement.as_deref(), op.resolved.as_ref()) else {
            continue;
        };
        let three_d = matches!(op.detail, StrategyDetail::Adaptive(_));
        let moves = op.path.moves();
        let cutting = || {
            moves
                .iter()
                .enumerate()
                .filter(|(_, m)| m.role == MoveRole::Cut)
        };
        // Straight to the bottom in one where it gives no stepdown: as deep
        // as any of its cuts went.
        let stepdown = r.passes.stepdown.unwrap_or_else(|| {
            cutting()
                .map(|(k, _)| f64::from(met.met(k).depth))
                .fold(0.0, f64::max)
        });
        let target = Target {
            diameter: met.diameter,
            load: r.passes.stepover,
            stepdown,
            slab: report.slab.unwrap_or(stepdown),
            feed: r.feeds.feed,
            arc: report.guards.target,
            limit: report.guards.limit,
            tolerance: job.tolerance,
        };
        let pitch = result.keyframes.get(i).map_or(f64::INFINITY, |k| k.pitch());
        let finer = target.raster();
        let again = if fine && finer < pitch {
            read_finely(job, index, result, i, finer)
                .ok()
                .flatten()
                .filter(|(_, p)| *p < pitch)
        } else {
            None
        };
        let w = worked.get(i);
        let asked = seconds_of(&op.path, None);
        let machine = w
            .and_then(|w| w.planned.as_ref())
            .map(|p| seconds_of(&op.path, Some(p)));
        let skin = three_d
            .then(|| skin_of(op, r, result, part, (i, &target)))
            .flatten();
        let inputs = Inputs {
            target,
            report,
            fine: again.as_ref().map(|(e, p)| (e, *p)),
            pitch,
            asked: &asked,
            machine: machine.as_deref(),
            planned: w.and_then(|w| w.planned.as_ref()),
            chips: w
                .and_then(|w| w.chips.as_ref())
                .and_then(|c| c.as_ref().ok()),
            skin,
        };
        out.push(Card {
            op: i,
            score: Scorecard::of(&op.path, met, &inputs),
        });
    }
    out
}

/// The stock operation `op`, the `i`th of its setup as `result` ran it from
/// `part`, resolved as `r`, left on the part square to its surface, against
/// `target`.
fn skin_of(
    op: &OperationResult,
    r: &Resolved,
    result: &SetupResult,
    part: &TriMesh,
    (i, target): (usize, &Target),
) -> Option<Skin> {
    let before = result.keyframes.get(i)?.unpack().ok()?;
    let after = result.keyframes.get(i + 1)?.unpack().ok()?;
    let lowest = op
        .path
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Cut)
        .map(|m| m.to.z)
        .reduce(f64::min)?;
    let leave = r.passes.stock_to_leave;
    let asked = skin::Asked {
        leave: (leave.radial, leave.axial),
        tolerance: target.tolerance,
        lowest,
        reach: target.stepdown + leave.radial.max(leave.axial) + target.diameter,
        // Two cells apart, or a thirty-second of the tool: the stock left
        // varies over a level's step, not over a cell.
        spacing: (2.0 * after.top().pitch()).max(target.diameter / 32.0),
    };
    Skin::of(part, &before, &after, &asked)
}

/// `a` over `b` as a percentage, nought where `b` is.
fn pct(a: f64, b: f64) -> String {
    if b > 0.0 {
        format!("{:.0}%", 100.0 * a / b)
    } else {
        "0%".into()
    }
}

/// `yes` or `no`.
fn yes(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

/// Where a most is.
fn at(m: &Most) -> String {
    format!("X{:.3} Y{:.3} Z{:.3}", m.point.x, m.point.y, m.point.z)
}

/// The run's two lines for `card`, operation `name`'s, on `machine` where
/// the setup has one: its three requirements, then its efficiency and where
/// its time goes.
pub fn lines(name: &str, card: &Card, machine: Option<&str>) -> [String; 2] {
    let s = &card.score;
    let t = &s.target;
    let section = s.section.map_or_else(
        || "nothing".to_string(),
        |m| {
            format!(
                "{:.2} mm² at {}, {:.2} of the target's {:.2} and {:.2} of the limit's",
                m.value,
                at(&m),
                s.section_share(),
                t.section(),
                if t.limit_section() > 0.0 {
                    m.value / t.limit_section()
                } else {
                    0.0
                }
            )
        },
    );
    let arc = s.arc.map_or_else(String::new, |a| {
        format!(
            "; the most arc at a level {:.1}° against the target's {:.1}° and the limit's {:.1}°",
            a.value.to_degrees(),
            t.arc.to_degrees(),
            t.limit.to_degrees()
        )
    });
    let skin = s.skin.map_or_else(
        || "skin not measured".to_string(),
        |k| {
            format!(
                "skin square to the part {:.2} to {:.2} mm, median {:.2}, against a median {:.2} \
                 asked; {:.0}% of {:.0} mm² past what was asked by more than the tolerance, the \
                 most {:.2} mm at X{:.3} Y{:.3} Z{:.3} (the most as a height {:.2}); {:.0} mm² \
                 with more than {:.1} mm, left rather than skin",
                k.least,
                k.most,
                k.median,
                k.asked,
                100.0 * k.over,
                k.area,
                k.excess,
                k.most_at.x,
                k.most_at.y,
                k.most_at.z,
                k.as_height,
                k.beyond,
                k.reach,
            )
        },
    );
    let guards = if s.guards.is_empty() {
        "yes, no guard changed the path".to_string()
    } else {
        let names: Vec<String> = s.guards.iter().map(|(g, n)| format!("{g} {n}")).collect();
        format!("no, {}", names.join(", "))
    };
    let first = format!(
        "{name}: scorecard: within the limit {}: the largest cut {section}, {} move(s) over it{arc}, \
         read at {:.3} mm{}; nothing reachable left {}: {}, {}; {skin}; a path without \
         guards {guards}",
        if s.limit_known() {
            yes(s.within_limit())
        } else {
            "not known"
        },
        s.over_limit,
        s.raster,
        if s.raster > t.raster() * (1.0 + 1e-9) {
            format!(", coarser than the {:.3} its load asks", t.raster())
        } else {
            String::new()
        },
        yes(s.complete()),
        Lengths::MM.some_area(s.left.0, 1),
        Lengths::MM.some_volume(s.left.1, 1),
    );
    let time = s.time();
    let efficiency = |on: bool| {
        s.efficiency(on)
            .map_or("-".into(), |e| format!("{:.0}%", 100.0 * e))
    };
    let machine_part = match (machine, s.machine) {
        (Some(m), Some(_)) => format!(", {} on machine '{m}'", efficiency(true)),
        _ => String::new(),
    };
    let work: Vec<String> = WORKS
        .iter()
        .zip(&s.work)
        .map(|(w, sp)| format!("{} {}", pct(sp.seconds, time), w.name()))
        .collect();
    let cuts: Vec<String> = CUTS
        .iter()
        .zip(&s.cuts)
        .filter(|(_, sp)| sp.seconds > 0.0)
        .map(|(c, sp)| {
            format!(
                "{} {}/{}",
                c.name(),
                pct(sp.seconds, time),
                pct(sp.removed, s.removed)
            )
        })
        .collect();
    let chip = {
        let [a, b, c, d] = s.chip;
        let all = a + b + c + d;
        format!(
            "; the chip over the chip asked, of the cutting time: under half {}, half to nine \
             tenths {}, about as asked {}, over {}",
            pct(a, all),
            pct(b, all),
            pct(c, all),
            pct(d, all)
        )
    };
    // Fed from the cut (decision 0070), the chip against the bite set: what
    // a pass at the load takes at the feed set.
    let raised: f64 = s.raised.iter().sum();
    let bite = if raised > 0.0 {
        let [a, b, c, d] = s.bite;
        let all = a + b + c + d;
        format!(
            "; fed from the cut, {} of the cutting time faster than set, {} of that over the \
             bite set; the chip over a pass at the load's: under half {}, half to nine tenths {}, \
             about as set {}, over {}",
            pct(raised, all),
            pct(s.raised[3], raised),
            pct(a, all),
            pct(b, all),
            pct(c, all),
            pct(d, all)
        )
    } else {
        String::new()
    };
    let window = s.window.map_or_else(String::new, |w| {
        let all: f64 = w.iter().sum();
        format!(
            "; against the bit's window {} below, {} inside, {} above",
            pct(w[0], all),
            pct(w[1], all),
            pct(w[2], all)
        )
    });
    let second = format!(
        "{name}: scorecard: efficiency {} at the feeds asked{machine_part}, {:.0} mm³ against \
         {:.0} mm³/min in {}; of its time {}, {} in air at the feed ({} of it down entries), {} \
         at the rapid rate; by kind, of time and of stock removed: {}{chip}{bite}{window}",
        efficiency(false),
        s.removed,
        t.rate(),
        minutes(time),
        work.join(", "),
        pct(s.air, time),
        pct(s.air_entries, time),
        pct(s.rapid, time),
        cuts.join(", "),
    );
    [first, second]
}
