//! What the checks note of whether an operation's path makes sense, from
//! what its tool met (CC241 to CC246, decision 0058). Each is a note: it
//! never fails a job, never stops a program being posted, and never moves
//! one. Each limit is the job's own setting or the measure's own
//! definition; a measure with neither is a figure only, in the app.

use camcraft_core::fixtures::{Fixtures, Held};
use camcraft_core::job::{CutDirection, Job, Links, Operation, SpindleDirection, StrategySpec};
use camcraft_core::load::SurfaceTravel;
use camcraft_core::load::sense::{Asked, Sense, seconds_of};
use camcraft_core::path::motion::Planned;
use camcraft_core::path::toolpath::Toolpath;
use camcraft_core::run::OperationResult;

use crate::checks::{Finding, Level};
use camcraft_core::say::Lengths;

/// What operation `spec` asks that the measures hold it to, its tool's
/// spindle turning `spindle`.
pub fn asked(spec: &Operation, spindle: SpindleDirection) -> Asked {
    let uses = spec.strategy.uses();
    Asked {
        direction: spec.strategy.direction(),
        safe_distance: spec.linking.safe_distance,
        // A finish of a surface: it follows the part down, rather than
        // cutting to a depth level by level as a 2D operation or a hole's
        // does by design.
        finishing: !uses.clears && uses.links == Links::OverPart,
        // A drill's plunge is its cut.
        drills: matches!(spec.strategy, StrategySpec::Drill { .. }),
        spindle,
    }
}

/// The smallest step the programs of setup `index` of `job`, generated for
/// `machine`, state, in millimetres: a unit of the last place of the
/// machine's post's profile, millimetres or inches, where an NC program
/// writes the setup on that machine. `None` where none does, or the post is
/// not one built in, as a profile file of the job's own is found from the
/// job's folder, which the checks are not told.
pub fn resolution_of(
    job: &camcraft_core::job::Job,
    index: usize,
    machine: Option<&str>,
) -> Option<f64> {
    use camcraft_post::profile::{Profile, ProgramUnits};
    let setup = job.setups.get(index)?;
    let output = job
        .outputs_of(&setup.name)
        .find(|o| Some(o.machine.as_str()) == machine)?;
    let p = Profile::builtin(job.post_of(output).ok()?)?.ok()?;
    Some(match p.units {
        ProgramUnits::Mm => 10f64.powi(-i32::from(p.format.axis_decimals)),
        ProgramUnits::Inch => 25.4 * 10f64.powi(-i32::from(p.format.inch_axis_decimals)),
    })
}

/// Operation `spec`'s tool, as its run `op` held it, held over `fixtures`
/// with all of each clearance kept, as the moves between cuts are planned
/// round them: what tells a lift a fixture forced from one that could have
/// stayed down ([`sense_of`]). The checks' CC243, the app's Analyze tab and
/// the proof each ask it, so all three count the same lifts. `None` where
/// the setup has no fixtures, or the tool cannot be built.
pub fn held_over<'a>(
    job: &Job,
    spec: &Operation,
    op: &OperationResult,
    fixtures: &'a Fixtures,
) -> Option<Held<'a>> {
    if fixtures.is_empty() {
        return None;
    }
    let (cutter, assembly) = crate::checks::fixtures::tool(job, spec, op).ok()?;
    fixtures
        .held(&cutter, &assembly.body(0.0, 0.0), 0.0, job.tolerance)
        .ok()
}

/// What `op`'s path comes to, where its tool's meeting was read, on a
/// machine as `planned` where one says how it moves; a lift whose way
/// straight across would come within a fixture's clearance, the tool held
/// over the setup's fixtures as `fixtures` holds it ([`held_over`]), not
/// one that could have stayed down; which side a finish cuts on read at the
/// surface it makes, as `surface` says where it is known
/// ([`crate::checks::chips::surface_of`]).
pub fn sense_of(
    op: &OperationResult,
    spec: &Operation,
    planned: Option<&Planned>,
    (fixtures, surface): (Option<&Held<'_>>, Option<&SurfaceTravel>),
) -> Option<Sense> {
    let met = op.engagement.as_deref()?;
    let seconds = seconds_of(&op.path, planned);
    let mut sense = Sense::of(
        &op.path,
        met,
        &seconds,
        planned,
        (&asked(spec, op.spindle), surface),
    );
    if let Some(held) = fixtures {
        sense.kept_off(&op.path, &seconds, |a, b| !held.clear(a, b));
    }
    Some(sense)
}

/// Where move `k` of `path` ends, as a report says it, in `u`.
fn at(path: &Toolpath, k: usize, u: Lengths) -> String {
    path.moves()
        .get(k)
        .map_or_else(String::new, |m| u.xyz(m.to))
}

/// `value`, a length in millimetres, in `u` to as many places as tell it
/// from `limit`, two at least in millimetres: a height over a limit by a
/// little never prints as the limit.
fn beyond(value: f64, limit: f64, u: Lengths) -> String {
    let places = (2..=6)
        .find(|&p| u.number(value, p) != u.number(limit, p))
        .unwrap_or(6);
    u.len(value, places)
}

/// Seconds as the app's tab says them: `m:ss`, or `h:mm:ss` past an hour.
fn clock(seconds: f64) -> String {
    // Whole seconds of a program: far inside `u64`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let s = seconds.max(0.0).round() as u64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn note(code: &'static str, message: String, detail: String, at_move: usize) -> Finding {
    Finding {
        level: Level::Note,
        code,
        message,
        detail,
        at_move: Some(at_move),
    }
}

/// What the checks note of an operation asked `asked`, its path `path` coming to `s`,
/// its program posted to `resolution`, the smallest step it states, where
/// that is known ([`resolution_of`]).
pub(crate) fn findings(
    path: &Toolpath,
    asked: &Asked,
    s: &Sense,
    resolution: Option<f64>,
    u: Lengths,
) -> Vec<Finding> {
    let at = |path: &Toolpath, k: usize| at(path, k, u);
    let mut out = Vec::new();

    // CC241: an entry that took less than the tool's own body.
    let starved: Vec<_> = s.starved().collect();
    if let Some(worst) = starved
        .iter()
        .min_by(|a, b| (a.removed / a.own.max(1e-9)).total_cmp(&(b.removed / b.own.max(1e-9))))
    {
        out.push(note(
            "CC241",
            format!(
                "{} of the {} helix or ramp entries {} down where most of the stock is \
                 already cut away. The emptiest took {} of the {} the tool's own body would, {} \
                 down, at {}.",
                starved.len(),
                s.entries.len(),
                if starved.len() == 1 { "goes" } else { "go" },
                u.volume(worst.removed, 0),
                u.volume(worst.own, 0),
                u.len(worst.depth, 1),
                at(path, worst.first)
            ),
            "An entry is there to open room for the tool. One that finds less stock than the \
             tool itself takes time and opens nothing."
                .into(),
            worst.first,
        ));
    }

    // CC242: an entry fed down further than the safe distance before it
    // meets material, by more than the reading can tell, a micron
    // (`deeper_than`), and than the program can state, a step of its last
    // place: the ramp's start and the floor it meets are each posted to
    // that, so a height over by less is one the program cannot be told to
    // start lower.
    let limit = asked.safe_distance + resolution.unwrap_or(0.0);
    let high: Vec<_> = s
        .entries
        .iter()
        .filter(|e| camcraft_core::load::deeper_than(e.above, limit))
        .collect();
    if let Some(worst) = high.iter().max_by(|a, b| a.above.total_cmp(&b.above)) {
        let fed: f64 = high.iter().map(|e| e.above_seconds).sum();
        out.push(note(
            "CC242",
            format!(
                "{} of the {} helix or ramp entries {} down more than the {} safe distance \
                 before reaching the stock, which takes {} in all. The highest starts {} above \
                 it, at {}.",
                high.len(),
                s.entries.len(),
                if high.len() == 1 { "feeds" } else { "feed" },
                u.len(asked.safe_distance, 2),
                clock(fed),
                beyond(worst.above, asked.safe_distance, u),
                at(path, worst.first)
            ),
            "The safe distance is how far above the stock the tool stops moving at rapid speed \
             and starts to feed. Feeding through the air above that takes time."
                .into(),
            worst.first,
        ));
    }

    // CC243: lifts that could have stayed down.
    let needless: Vec<_> = s.needless().collect();
    if let Some(first) = needless.first() {
        out.push(note(
            "CC243",
            format!(
                "{} of the {} lifts could have stayed down, as nothing in the stock was in the \
                 way. Going up, across and down again takes {} for them. The first leaves at \
                 {}.",
                needless.len(),
                s.lifts.len(),
                clock(s.needless_seconds),
                at(path, first.from)
            ),
            format!(
                "This is checked against the simulated stock as it stood when the tool left. \
                 Each lift rose more than the {} safe distance above a straight line across, \
                 at the higher of where it left the stock and where it came back.",
                u.len(asked.safe_distance, 2)
            ),
            first.from,
        ));
    }

    // CC244: passes cutting mostly on the side not asked.
    if let Some(worst) = s.against.iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
        let (asked_way, other) = match asked.direction {
            Some(CutDirection::Conventional) => ("conventional", "climb"),
            _ => ("climb", "conventional"),
        };
        // A finish's, read at the surface it makes; else from where what
        // the tool takes lies.
        let one = s.against.len() == 1;
        let their = if one { "its" } else { "their" };
        let (cutting, why) = if s.at_surface {
            (
                format!("more than half {their} surface"),
                "This is read at the surface each pass makes. When climb milling, the edge \
                 comes to the surface against the way the tool goes, and presses its fibres in.",
            )
        } else {
            (
                format!("more than half {their} cutting"),
                match asked.spindle {
                    SpindleDirection::Clockwise => {
                        "With the spindle turning clockwise, climbing has the stock on the \
                         tool's right as it goes."
                    }
                    SpindleDirection::CounterClockwise => {
                        "With the spindle turning counter-clockwise, climbing has the stock \
                         on the tool's left as it goes."
                    }
                },
            )
        };
        out.push(note(
            "CC244",
            format!(
                "{} of the {} passes {} {cutting} by {other} milling, though {asked_way} \
                 milling was asked. The worst, {:.0}%, starts at {}.",
                s.against.len(),
                s.held,
                match (one, s.at_surface) {
                    (true, true) => "makes",
                    (true, false) => "does",
                    (false, true) => "make",
                    (false, false) => "do",
                },
                100.0 * worst.1,
                at(path, worst.0)
            ),
            why.into(),
            worst.0,
        ));
    }

    // CC245: a finish cutting deeper than its whole bit.
    if s.deeper_than_bit.length > 0.0
        && let Some((k, depth)) = s.deepest
    {
        out.push(note(
            "CC245",
            format!(
                "This finishing operation cuts deeper than its whole bit for {} ({}), and \
                 deeper than half of it for {}. The deepest is {}, at {}.",
                u.len(s.deeper_than_bit.length, 0),
                clock(s.deeper_than_bit.seconds),
                u.len(s.deeper_than_half.length, 0),
                u.len(depth, 2),
                at(path, k)
            ),
            "A finish is meant to take only what roughing left. This is roughing work: rough \
             it first."
                .into(),
            k,
        ));
    }

    // CC246: the entry feeds doing most of the work; a drill's plunge is its
    // cut.
    if !asked.drills
        && s.in_material > 0.0
        && s.entry_feed > 0.5 * s.in_material
        && let Some(k) = s.longest_entry_feed
    {
        out.push(note(
            "CC246",
            format!(
                "{:.0}% of the cutting time is at the ramp or plunge feed, so the slow feed \
                 does most of the work. The longest such move ends at {}.",
                100.0 * s.entry_feed / s.in_material,
                at(path, k)
            ),
            format!(
                "{} of {} of cutting.",
                clock(s.entry_feed),
                clock(s.in_material)
            ),
            k,
        ));
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use camcraft_core::job::StrategySpec;
    use camcraft_core::load::sense::{Deep, EntryRead, Lift};
    use camcraft_core::path::toolpath::MoveRole;
    use glam::dvec3;

    use super::*;
    use crate::test_support::small_job;

    /// Each measure past its limit is noted, at its worst move; one within
    /// every limit is noted nowhere. Each is a note.
    #[test]
    fn each_measure_past_its_limit_is_noted() {
        let mut job = small_job();
        job.setups[0].operations[0].strategy = StrategySpec::Pocket {
            conventional: false,
        };
        let spec = &job.setups[0].operations[0];
        let mut path = Toolpath::new();
        path.rapid_to(dvec3(0.0, 0.0, 5.0)).unwrap();
        for k in 1..6 {
            path.feed_to(dvec3(f64::from(k), 0.0, -1.0), MoveRole::Cut, 1000.0)
                .unwrap();
        }
        assert!(
            findings(
                &path,
                &asked(spec, SpindleDirection::Clockwise),
                &Sense::default(),
                None,
                Lengths::MM,
            )
            .is_empty()
        );
        // Turning back is a figure only: an offset pocket turns back at
        // every ring by design.
        let turning = Sense {
            turns: [3, 0, 0, 3, 0, 0, 0],
            sharpest: Some((2, 175.0)),
            ..Sense::default()
        };
        assert!(
            findings(
                &path,
                &asked(spec, SpindleDirection::Clockwise),
                &turning,
                None,
                Lengths::MM,
            )
            .is_empty()
        );
        let s = Sense {
            entries: vec![EntryRead {
                first: 1,
                last: 2,
                helix: true,
                removed: 1.0,
                own: 100.0,
                depth: 3.0,
                above: 2.0 * spec.linking.safe_distance + 1.0,
                above_seconds: 1.0,
            }],
            lifts: vec![Lift {
                from: 2,
                to: 4,
                along: 0.0,
                clear: true,
                rise: 2.0 * spec.linking.safe_distance + 1.0,
            }],
            safe_distance: spec.linking.safe_distance,
            needless_seconds: 3.0,
            passes: 3,
            held: 2,
            against: vec![(3, 0.8)],
            turns: [1, 0, 0, 0, 0, 0, 0],
            sharpest: Some((4, 170.0)),
            deeper_than_bit: Deep {
                length: 10.0,
                seconds: 1.0,
            },
            deepest: Some((5, 12.0)),
            in_material: 10.0,
            entry_feed: 6.0,
            longest_entry_feed: Some(1),
            ..Sense::default()
        };
        let found = findings(
            &path,
            &asked(spec, SpindleDirection::Clockwise),
            &s,
            None,
            Lengths::MM,
        );
        let codes: Vec<_> = found.iter().map(|f| (f.code, f.at_move)).collect();
        assert_eq!(
            codes,
            [
                ("CC241", Some(1)),
                ("CC242", Some(1)),
                ("CC243", Some(2)),
                ("CC244", Some(3)),
                ("CC245", Some(5)),
                ("CC246", Some(1)),
            ]
        );
        assert!(found.iter().all(|f| f.level == Level::Note));
        // CC244 counts the passes held to the way asked, and says which side
        // climbing is for the way the spindle turns.
        let cc244 = |spindle| {
            findings(&path, &asked(spec, spindle), &s, None, Lengths::MM)
                .into_iter()
                .find(|f| f.code == "CC244")
                .unwrap()
        };
        let f = cc244(SpindleDirection::Clockwise);
        assert!(
            f.message.starts_with("1 of the 2 passes does"),
            "{}",
            f.message
        );
        assert!(
            f.detail
                .contains("turning clockwise, climbing has the stock on the tool's right")
        );
        let f = cc244(SpindleDirection::CounterClockwise);
        assert!(
            f.detail
                .contains("turning counter-clockwise, climbing has the stock on the tool's left"),
            "{}",
            f.detail
        );
    }

    /// An entry fed down from a micron or so over the safe distance, less
    /// than the program states a height to, is not noted; one over by more
    /// is, its height printed to as many places as tell it from the limit.
    #[test]
    fn an_entry_over_the_safe_distance_by_less_than_a_step_is_not_noted() {
        let job = small_job();
        let spec = &job.setups[0].operations[0];
        let safe = spec.linking.safe_distance;
        let mut path = Toolpath::new();
        path.rapid_to(dvec3(0.0, 0.0, 5.0)).unwrap();
        path.feed_to(dvec3(5.0, 0.0, -1.0), MoveRole::Ramp, 600.0)
            .unwrap();
        let fed = |above: f64| Sense {
            entries: vec![EntryRead {
                first: 1,
                last: 1,
                helix: false,
                removed: 100.0,
                own: 100.0,
                depth: 1.0,
                above,
                above_seconds: 1.0,
            }],
            safe_distance: safe,
            ..Sense::default()
        };
        let noted = |above: f64, resolution: Option<f64>| {
            findings(
                &path,
                &asked(spec, SpindleDirection::Clockwise),
                &fed(above),
                resolution,
                Lengths::MM,
            )
            .into_iter()
            .find(|f| f.code == "CC242")
        };
        // A bowl's entry read 1.26 µm over: under a millimetre program's
        // last place, and a micron the reading itself cannot tell.
        assert!(noted(safe + 0.001_257, Some(0.001)).is_none());
        let over = noted(safe + 0.004, Some(0.001)).unwrap();
        assert!(
            over.message
                .contains(&format!("The highest starts {:.3} mm", safe + 0.004)),
            "{}",
            over.message
        );
        // Without a known resolution, held to the reading's micron alone.
        assert!(noted(safe + 0.001_257, None).is_some());
        assert!(noted(safe + 0.000_9, None).is_none());
    }
}
