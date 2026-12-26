//! Every post read back as a controller would, against the path it was posted
//! from: each built-in profile in every way it can be set to write, in both
//! units, over paths with arcs of every size, way and plane. And programs
//! broken on purpose, one fault each, so the check is shown to catch what it
//! is there to catch.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use camcraft_core::job::{Coolant, SpindleDirection};
use camcraft_core::path::toolpath::{Arc, Entry, Linked, Move, MoveKind, MoveRole, Toolpath};
use camcraft_core::strategy::drilling::DrillParams;
use camcraft_post::op::{ProgramSpec, Source, lower, lower_all, lower_traced};
use camcraft_post::profile::{ArcStyle, Profile, ProgramUnits, ToolChangeStyle};
use camcraft_post::readback::{check, check_all, check_traced};
use camcraft_post::render::{render, render_traced};
use common::{BUILD, drilled, drilled_as, drilling, fixture, spec};
use glam::{DVec3, dvec3};

fn post(path: &Toolpath, spec: &ProgramSpec, profile: &Profile) -> String {
    render(&lower(path, spec).unwrap(), profile, "readback", BUILD)
        .unwrap()
        .0
}

/// `path` posted with `spec` for `profile`, read back against it, and each
/// line's source, as the post records it, checked against what the line
/// does read back: the same text whether posted with its sources or not.
fn reads_back(path: &Toolpath, spec: &ProgramSpec, profile: &Profile, what: &str) {
    let text = post(path, spec, profile);
    if let Err(p) = check(&text, path, spec, profile) {
        panic!("{what} does not read back: {p}\n{text}");
    }
    let (traced, from) = traced(&[(path, spec)], profile, "readback");
    assert_eq!(
        traced, text,
        "{what}: posted with its sources, another text"
    );
    if let Err(p) = check_traced(&text, &[(path, spec)], profile, &from) {
        panic!("{what}: a line's source is not what it does: {p}\n{text}");
    }
}

/// `parts` posted as one program named `name`, with each line's source; the
/// report counts the lines there are.
fn traced(
    parts: &[(&Toolpath, &ProgramSpec)],
    profile: &Profile,
    name: &str,
) -> (String, Vec<Option<Source>>) {
    let (ops, from) = lower_traced(parts).unwrap();
    let (text, report, lines) = render_traced(&ops, &from, profile, name, BUILD).unwrap();
    assert_eq!(report.lines, u64::try_from(lines.len()).unwrap(), "{name}");
    (text, lines)
}

/// Each built-in profile, and each way a profile can be set to write.
fn profiles() -> Vec<(String, Profile)> {
    let mut out = Vec::new();
    for name in Profile::builtin_names() {
        let p = Profile::builtin(name).unwrap().unwrap();
        let mut variant = |what: &str, change: &dyn Fn(&mut Profile)| {
            let mut v = p.clone();
            change(&mut v);
            out.push((format!("{name} {what}"), v));
        };
        variant("as built", &|_| {});
        variant("with radius arcs", &|v| v.arc_style = ArcStyle::R);
        variant("with centre arcs", &|v| v.arc_style = ArcStyle::Ij);
        variant("numbered", &|v| v.numbering.enabled = true);
        variant("with trailing zeros", &|v| {
            v.format.strip_trailing_zeros = false
        });
        variant("with nothing suppressed", &|v| {
            v.modal.suppress_motion = false;
            v.modal.suppress_axes = false;
            v.modal.suppress_feed = false;
        });
        variant("without going up or home", &|v| {
            v.safe_retract.clear();
            v.end_home.clear();
        });
        variant("changing by hand", &|v| {
            v.tool_change = ToolChangeStyle::Pause
        });
        variant("changing by M6", &|v| v.tool_change = ToolChangeStyle::M6);
        variant("with a length offset", &|v| v.length_offset = true);
        variant("without a length offset", &|v| v.length_offset = false);
        variant("with helices straightened", &|v| v.helical_arcs = false);
        variant("with helices as arcs", &|v| v.helical_arcs = true);
        variant("changing no tool", &|v| {
            v.tool_change = ToolChangeStyle::None
        });
        variant("ending at the file's end", &|v| {
            v.ends_at_file_end = true;
            v.footer.retain(|l| l != "M30");
        });
        variant("ending with M30", &|v| {
            v.ends_at_file_end = false;
            if !v.footer.iter().any(|l| l == "M30") {
                v.footer.push("M30".into());
            }
        });
    }
    out
}

/// Arcs a path can hold, chained: level, upright about X and about Y, each
/// way, from a hair of a turn to a whole one, small and large, level and as
/// helices.
fn arcs() -> Toolpath {
    let mut t = Toolpath::new();
    t.rapid_to(dvec3(0.0, 0.0, 30.0)).unwrap();
    t.feed_to(dvec3(0.0, 0.0, 0.0), MoveRole::Plunge, 300.0)
        .unwrap();
    let mut from = DVec3::ZERO;
    let sweeps = [0.05, 0.5, FRAC_PI_2, 2.0, PI, 4.0, 3.0 * FRAC_PI_2, TAU];
    let radii = [0.8, 6.0, 250.0];
    let mut i = 0u32;
    for axis in [DVec3::Z, DVec3::X, DVec3::Y, -DVec3::Z] {
        for &r in &radii {
            for &s in &sweeps {
                for sign in [1.0, -1.0] {
                    i += 1;
                    // The centre square to the axis from where the arc starts.
                    let side = axis.any_orthogonal_vector().normalize();
                    let centre = from + side * r;
                    // Every third a helix, moving along its axis as it turns.
                    let drop = if i.is_multiple_of(3) { -0.7 } else { 0.0 };
                    let arc = Arc {
                        centre,
                        axis,
                        sweep: sign * s,
                    };
                    let to = arc.point_at(from, from + axis * drop, 1.0);
                    t.arc_to(to, arc, MoveRole::Cut, 900.0 + 10.0 * f64::from(i % 4))
                        .unwrap();
                    from = to;
                    // A straight between some, so arcs follow lines too.
                    if i.is_multiple_of(5) {
                        from += dvec3(1.25, -0.5, 0.0);
                        t.feed_to(from, MoveRole::Cut, 1200.0).unwrap();
                    }
                }
            }
        }
    }
    t.feed_to(from + DVec3::Z * 30.0, MoveRole::Retract, 900.0)
        .unwrap();
    t
}

/// Every profile, set every way, in both units: the fixture and the arcs.
#[test]
fn every_post_reads_back_to_its_path() {
    let paths = [("the fixture", fixture()), ("the arcs", arcs())];
    for (name, profile) in profiles() {
        for units in [ProgramUnits::Mm, ProgramUnits::Inch] {
            let spec = ProgramSpec { units, ..spec() };
            for (what, path) in &paths {
                reads_back(
                    path,
                    &spec,
                    &profile,
                    &format!("{what} for {name} in {units:?}"),
                );
            }
        }
    }
}

/// Holes as canned cycles, plain, with a pause and pecked, read back as the
/// holes they drill, in every profile that is set to take cycles.
#[test]
fn drilling_cycles_read_back_to_their_holes() {
    for (name, mut profile) in profiles() {
        profile.drill_cycles = true;
        for units in [ProgramUnits::Mm, ProgramUnits::Inch] {
            for (peck, dwell) in [(None, None), (Some(2.0), None), (None, Some(0.5))] {
                let spec = ProgramSpec {
                    units,
                    ..drilling(peck, dwell)
                };
                reads_back(
                    &drilled(peck),
                    &spec,
                    &profile,
                    &format!("holes ({peck:?}, {dwell:?}) for {name} in {units:?}"),
                );
            }
        }
    }
}

/// Holes pecked by their depth, each peck backing out and coming back down
/// at rapid to just above where it had drilled to, read back to their path
/// in every profile and both units: as their moves, a rapid down each hole
/// after the first peck; on a profile that takes cycles, a peck cycle, which
/// comes back down at rapid itself.
#[test]
fn pecks_back_down_at_rapid_read_back() {
    // 6.5 mm deep with a 1 mm drill: past five diameters, so out of the
    // hole between pecks.
    let params = DrillParams {
        peck: Some(2.0),
        by_depth: Some(1.0),
    };
    let path = drilled_as(&params);
    for (name, mut profile) in profiles() {
        for cycles in [false, true] {
            profile.drill_cycles = cycles;
            for units in [ProgramUnits::Mm, ProgramUnits::Inch] {
                let what = format!("{name}, cycles {cycles}, {units:?}");
                let mut spec = ProgramSpec {
                    units,
                    ..drilling(Some(2.0), None)
                };
                if !cycles {
                    spec.drill = None;
                }
                let text = post(&path, &spec, &profile);
                assert_eq!(has_cycles(&text), cycles, "{what}:\n{text}");
                reads_back(&path, &spec, &profile, &what);
            }
        }
    }
}

/// Holes posted as their moves pause at each one's bottom where asked,
/// plain or pecked, in every profile and both units, and on a profile that
/// takes cycles where the holes both peck and pause, which no cycle does: a
/// dwell word after the move to each bottom, read back and counted. A pause
/// left out, or one too many, is refused.
#[test]
fn a_pause_at_each_holes_bottom_reads_back() {
    for (name, mut profile) in profiles() {
        for cycles in [false, true] {
            profile.drill_cycles = cycles;
            for units in [ProgramUnits::Mm, ProgramUnits::Inch] {
                for peck in [None, Some(2.0)] {
                    if cycles && peck.is_none() {
                        continue;
                    }
                    let what = format!("{name}, cycles {cycles}, {units:?}, peck {peck:?}");
                    // A session asks for cycles only of a profile that takes them.
                    let mut spec = ProgramSpec {
                        units,
                        hole_dwell: Some(0.5),
                        ..drilling(peck, Some(0.5))
                    };
                    if !cycles {
                        spec.drill = None;
                    }
                    let path = drilled(peck);
                    let text = post(&path, &spec, &profile);
                    let pauses: Vec<&str> = text.lines().filter(|l| l.contains("G4 ")).collect();
                    assert_eq!(pauses.len(), 3, "{what}:\n{text}");
                    if let Err(p) = check(&text, &path, &spec, &profile) {
                        panic!("{what} does not read back: {p}\n{text}");
                    }
                    // Each pause straight after the move to a hole's bottom.
                    let lines: Vec<&str> = text.lines().collect();
                    for (i, l) in lines.iter().enumerate() {
                        if l.contains("G4 ") {
                            assert!(
                                lines[i - 1].contains("Z-1.5") || lines[i - 1].contains("0591"),
                                "{what}: {} before a pause\n{text}",
                                lines[i - 1]
                            );
                        }
                    }
                    let first = pauses[0];
                    let missing = text.replacen(&format!("{first}\n"), "", 1);
                    let err = check(&missing, &path, &spec, &profile).unwrap_err();
                    assert!(err.to_string().contains("no pause"), "{what}: {err}");
                    let twice =
                        text.replacen(&format!("{first}\n"), &format!("{first}\n{first}\n"), 1);
                    let err = check(&twice, &path, &spec, &profile).unwrap_err();
                    assert!(err.to_string().contains("has 4 dwell(s)"), "{what}: {err}");
                }
            }
        }
    }
    // Asked for none, a pause in the program is refused.
    let profile = Profile::builtin("grbl").unwrap().unwrap();
    let spec = ProgramSpec {
        drill: None,
        ..drilling(None, None)
    };
    let path = drilled(None);
    let text = post(&path, &spec, &profile);
    assert!(!text.contains("G4 "));
    let line = text.lines().find(|l| l.contains("Z-1.5")).unwrap();
    let paused = text.replacen(line, &format!("{line}\nG4 P0.5"), 1);
    let err = check(&paused, &path, &spec, &profile).unwrap_err();
    assert!(err.to_string().contains("has 1 dwell(s)"), "{err}");
}

/// The fixture posted for `profile`, with one fault put in: `from` (which
/// must be there, once, as written) replaced by `to`.
fn broken(
    profile: &str,
    units: ProgramUnits,
    from: &str,
    to: &str,
) -> (String, Toolpath, ProgramSpec, Profile) {
    let profile = Profile::builtin(profile).unwrap().unwrap();
    let path = fixture();
    let spec = ProgramSpec { units, ..spec() };
    let text = post(&path, &spec, &profile);
    assert_eq!(
        text.matches(from).count(),
        1,
        "{from:?} is not in the program once:\n{text}"
    );
    check(&text, &path, &spec, &profile).unwrap();
    (text.replace(from, to), path, spec, profile)
}

/// Each fault is caught, and said: the first thing the program does wrong.
#[test]
fn faults_are_caught() {
    use ProgramUnits::{Inch, Mm};
    let faults: &[(&str, ProgramUnits, &str, &str, &str)] = &[
        // An arc the wrong way round.
        (
            "masso",
            Mm,
            "G17 G2 X12. Y11.5",
            "G17 G3 X12. Y11.5",
            "strays",
        ),
        // Its centre on the other side.
        ("masso", Mm, "I2. J0.", "I-2. J0.", "strays"),
        // A lead in the wrong plane.
        ("masso", Mm, "G18 G2", "G19 G2", "not a centre offset"),
        // Inches read as millimetres.
        (
            "masso-inch",
            Inch,
            "N15 G20",
            "N15 G21",
            "on its way to the path's start",
        ),
        // A cut made a rapid.
        (
            "grbl",
            Mm,
            "G1 Z1 F250",
            "G0 Z1 F250",
            "a rapid where the path cuts",
        ),
        // The wrong feed.
        ("grbl", Mm, "X10 F1200", "X10 F1300", "feeds at 1300.000"),
        // A feed in inches off by two of its last place, 0.5 mm/min: half its
        // last place, 0.005 in/min, is all the rounding allows.
        (
            "masso-inch",
            Inch,
            "X0.3937 F47.24",
            "X0.3937 F47.26",
            "feeds at 1200.404",
        ),
        // A cut left out.
        (
            "masso-inch",
            Inch,
            "N85 Y0.374\n",
            "",
            "where move 5 of the path goes",
        ),
        ("grbl", Mm, "Y9.5\n", "", "where move 5 of the path goes"),
        // Not raised before the tool change, so across at a height not known.
        (
            "masso",
            Mm,
            "N25 G28 G91 Z0\nN30 G90\n",
            "",
            "goes across at a height not known",
        ),
        // Across and down together from nowhere known.
        (
            "grbl",
            Mm,
            "G0 Z25\nX0 Y0",
            "G0 X0 Y0 Z25",
            "across and down at once",
        ),
        // The wrong tool, the wrong offset, the wrong length.
        ("centroid-avid", Mm, "T3 M6", "T4 M6", "before tool 3 is in"),
        ("centroid-avid", Mm, "\nG54\n", "\nG55\n", "G54 is selected"),
        (
            "centroid-avid",
            Mm,
            "G43 Z25 H3",
            "G43 Z25 H4",
            "tool 4's length",
        ),
        // Z not sent home before the change, so across at a height not known.
        (
            "centroid-avid",
            Mm,
            "M5\nG53 G0 Z0\n(6MM",
            "M5\n(6MM",
            "height not known",
        ),
        // The spindle not stopped for the change, not started, at the wrong
        // speed; the coolant left off.
        (
            "centroid-avid",
            Mm,
            "M5\nG53 G0 Z0\n(6MM",
            "G53 G0 Z0\n(6MM",
            "without stopping the spindle",
        ),
        ("grbl", Mm, "S18000 M3\n", "", "before the spindle turns"),
        (
            "centroid-avid",
            Inch,
            "S18000 M3",
            "S12000 M3",
            "before the spindle turns",
        ),
        ("masso", Mm, "N50 M8\n", "", "coolant not Flood"),
        // Down after the last cut, and an end with the spindle on.
        (
            "grbl",
            Mm,
            "M9\n",
            "M9\nG0 Z0\n",
            "goes down after the path has ended",
        ),
        (
            "centroid-avid",
            Mm,
            "M5\nG53 G0 Z0\nG0 X0 Y0",
            "G53 G0 Z0\nG0 X0 Y0",
            "ends with the spindle on",
        ),
        // No end at all.
        ("masso", Mm, "N155 M30\n", "", "no end"),
        // For a control with no tool change and no end word: a tool selected
        // and changed, an end word it does not take, and the file ending with
        // the spindle on.
        (
            "cutcontrol",
            Mm,
            "(fit tool 3",
            "T3 M6\n(fit tool 3",
            "changes a tool on a control that has no tool change",
        ),
        (
            "cutcontrol",
            Mm,
            "G53 G0 Z0\nM9\n",
            "G53 G0 Z0\nM9\nM30\n",
            "does not take",
        ),
        (
            "cutcontrol",
            Mm,
            "M5\nG53 G0 Z0\nM9\n",
            "G53 G0 Z0\nM9\n",
            "ends with the spindle on, at the end of the file",
        ),
        // Something the reader does not know.
        (
            "grbl",
            Mm,
            "G90 G94 G17",
            "G90 G94 G17 G41",
            "G41 is not understood",
        ),
    ];
    for &(profile, units, from, to, said) in faults {
        let (text, path, spec, profile) = broken(profile, units, from, to);
        match check(&text, &path, &spec, &profile) {
            Ok(()) => panic!("{from:?} made {to:?} was not caught:\n{text}"),
            Err(p) => assert!(
                p.to_string().contains(said),
                "{from:?} made {to:?} was caught as {p:?}, not {said:?}\n{text}"
            ),
        }
    }
}

/// Faults in drilling: back only to R between holes, pecks too deep, a hole
/// not drilled to its bottom, a rapid into what is not drilled.
#[test]
fn drilling_faults_are_caught() {
    let mut profile = Profile::builtin("masso").unwrap().unwrap();
    profile.drill_cycles = true;
    let faults: &[(Option<f64>, &str, &str, &str)] = &[
        (
            Some(2.0),
            "N60 G98",
            "N60 G99",
            "below where the path goes across",
        ),
        (
            Some(2.0),
            "X10. Y10. Z-1.5 R7. Q2.",
            "X10. Y10. Z-1.5 R7. Q5.",
            "pecks deeper",
        ),
        (
            None,
            "X30. Y10. Z-1.5",
            "X30. Y10. Z-1.",
            "before hole 2 is drilled to its bottom",
        ),
        (
            None,
            "X30. Y10. Z-1.5 R7.",
            "X30. Y10. Z-1.5 R-1.",
            "rapids to Z-1.000 in hole 2",
        ),
        (None, "X30. Y10.", "X31. Y10.", "where hole 2 is"),
    ];
    for &(peck, from, to, said) in faults {
        let spec = drilling(peck, None);
        let path = drilled(peck);
        let text = post(&path, &spec, &profile);
        assert_eq!(text.matches(from).count(), 1, "{from:?}:\n{text}");
        check(&text, &path, &spec, &profile).unwrap();
        let text = text.replace(from, to);
        match check(&text, &path, &spec, &profile) {
            Ok(()) => panic!("{from:?} made {to:?} was not caught:\n{text}"),
            Err(p) => assert!(p.to_string().contains(said), "{p}\n{text}"),
        }
    }
}

/// An arc too short across for its ends to stay apart once rounded would
/// read as a full circle; it is written as straight moves instead, and
/// reads back to the arc.
#[test]
fn an_arc_too_short_to_write_reads_back_to_itself() {
    let mut t = Toolpath::new();
    t.rapid_to(dvec3(0.0, 0.0, 10.0)).unwrap();
    t.feed_to(DVec3::ZERO, MoveRole::Plunge, 300.0).unwrap();
    // A hair of a turn, either way; and whole turns of a tiny helix.
    for (r, sweep, drop) in [
        (0.8, 0.0005, 0.0),
        (5.0, 0.0001, 0.0),
        (0.8, -0.0004, 0.0),
        (0.1, TAU, -0.2),
    ] {
        let from = t.end().unwrap();
        let arc = Arc {
            centre: from + DVec3::X * r,
            axis: DVec3::Z,
            sweep,
        };
        let to = arc.point_at(from, from + DVec3::Z * drop, 1.0);
        t.arc_to(to, arc, MoveRole::Cut, 1000.0).unwrap();
    }
    t.feed_to(dvec3(5.0, 0.0, -0.2), MoveRole::Cut, 1000.0)
        .unwrap();
    for (name, profile) in profiles() {
        for units in [ProgramUnits::Mm, ProgramUnits::Inch] {
            let spec = ProgramSpec { units, ..spec() };
            let text = post(&t, &spec, &profile);
            let arc = |w: &str| matches!(w, "G2" | "G3" | "G02" | "G03");
            assert!(
                !text.split_whitespace().any(arc),
                "{name} wrote a short arc as an arc:\n{text}"
            );
            reads_back(
                &t,
                &spec,
                &profile,
                &format!("short arcs for {name} in {units:?}"),
            );
        }
    }
}

/// Moves shorter than a written step, one after another, as the rings of a
/// pocket leave them where two of their corners all but meet: the tool is at
/// the end of each before its line is read, and the lines still come, each to
/// its own rounded place. The first run is from `examples/rail-jig.camcraft`,
/// whose roughing would not post for it.
#[test]
fn moves_shorter_than_a_step_read_back_one_after_another() {
    let mut t = Toolpath::new();
    t.rapid_to(dvec3(99.1613, 132.0911, 80.0)).unwrap();
    t.feed_to(dvec3(99.1613, 132.0911, 73.2), MoveRole::Plunge, 300.0)
        .unwrap();
    for (x, y) in [
        (99.2355, 131.4005),
        (99.2357, 131.4006),
        (99.236, 131.3978),
        (99.2376, 131.3806),
        (99.2734, 131.0483),
    ] {
        t.feed_to(dvec3(x, y, 73.2), MoveRole::Cut, 2000.0).unwrap();
    }
    // And a walk of steps from a tenth of a micron to six, turning as it goes.
    let mut at = t.end().unwrap();
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        // Its top 24 bits, as a fraction.
        u32::try_from(seed >> 40).map_or(0.0, f64::from) / f64::from(1u32 << 24)
    };
    for _ in 0..2000 {
        let step = 0.0001 + 0.0059 * next();
        let turn = TAU * next();
        at += dvec3(turn.cos(), turn.sin(), 0.0) * step;
        t.feed_to(at, MoveRole::Cut, 2000.0).unwrap();
    }
    t.feed_to(at + DVec3::X * 5.0, MoveRole::Cut, 2000.0)
        .unwrap();
    for (name, profile) in profiles() {
        for units in [ProgramUnits::Mm, ProgramUnits::Inch] {
            let spec = ProgramSpec { units, ..spec() };
            reads_back(
                &t,
                &spec,
                &profile,
                &format!("short moves for {name} in {units:?}"),
            );
        }
    }
}

/// Whether `text` writes a canned drilling cycle.
fn has_cycles(text: &str) -> bool {
    text.split_whitespace()
        .any(|w| matches!(w, "G81" | "G82" | "G83"))
}

/// The drilled holes but the one `skip` names, as the holder check leaves
/// them: each pass kept whole, link and all, and still saying which hole it
/// is.
fn drilled_but(skip: u32) -> Toolpath {
    let all = drilled(None);
    let mut kept = Toolpath::new();
    for pass in all.pass_list() {
        if pass.facts.target != Some(skip) {
            kept.append_pass(pass).unwrap();
        }
    }
    kept
}

/// A cycle is posted for each hole the path holds, and only for it: a hole
/// left out of the path gets no cycle, and a program with a cycle where the
/// path has no hole does not read back to it.
#[test]
fn a_cycle_is_posted_for_each_hole_of_the_path_and_no_other() {
    let mut profile = Profile::builtin("masso").unwrap().unwrap();
    profile.drill_cycles = true;
    let spec = drilling(None, None);
    let two = drilled_but(1);
    let text = post(&two, &spec, &profile);
    assert!(has_cycles(&text), "{text}");
    assert!(text.contains("X10. Y10. Z-1.5"), "{text}");
    assert!(
        !text.contains("X30. Y10."),
        "the hole left out is drilled:\n{text}"
    );
    check(&text, &two, &spec, &profile).unwrap();
    // All three posted, read back against the path that holds two.
    let three = post(&drilled(None), &spec, &profile);
    assert!(check(&three, &two, &spec, &profile).is_err(), "{three}");
}

/// `t` with each hole come down to at `feed` onto its R plane from a
/// millimetre above it, where it came down at rapid.
fn fed_down(t: &Toolpath, feed: f64) -> Toolpath {
    let mut out = Toolpath::new();
    for pass in t.pass_list() {
        let mut join = pass.join_moves.to_vec();
        if let Some(last) = join.last_mut() {
            let r = last.to;
            last.to.z += 1.0;
            join.push(Move {
                to: r,
                kind: MoveKind::Linear,
                role: MoveRole::Plunge,
                feed: Some(feed),
            });
        }
        let start = out.len();
        out.append(&join).unwrap();
        out.join_from(start, Linked::Lifted(Entry::Plunge), pass.facts)
            .unwrap();
        out.append(pass.body).unwrap();
    }
    out
}

/// A hole that is not exactly what its cycle would do is no cycle: the whole
/// operation is posted as its moves, and reads back to them.
#[test]
fn a_hole_that_is_not_its_cycle_is_posted_as_moves() {
    let mut profile = Profile::builtin("masso").unwrap().unwrap();
    profile.drill_cycles = true;
    let cycles = drilling(None, None);
    // The moves alone, saying nothing of which hole is which.
    let mut untold = Toolpath::new();
    untold.append(drilled(None).moves()).unwrap();
    // Across above the clearance height the cycles go across at.
    let mut low = drilling(None, None);
    if let Some(d) = low.drill.as_mut() {
        d.clearance = 10.0;
    }
    let cases = [
        ("untold", untold, cycles.clone()),
        ("pecked, the cycle not", drilled(Some(2.0)), cycles.clone()),
        (
            "the cycle pecked, not the path",
            drilled(None),
            drilling(Some(2.0), None),
        ),
        (
            "fed down to its R plane at another feed",
            fed_down(&drilled(None), 400.0),
            cycles.clone(),
        ),
        ("across above the clearance", drilled(None), low),
    ];
    for (what, path, spec) in cases {
        let text = post(&path, &spec, &profile);
        assert!(!has_cycles(&text), "{what}: posted as cycles:\n{text}");
        check(&text, &path, &spec, &profile).unwrap_or_else(|p| panic!("{what}: {p}\n{text}"));
    }
    // And untouched, it is its cycles.
    let text = post(&drilled(None), &cycles, &profile);
    assert!(has_cycles(&text), "{text}");
}

/// A hole the path comes down to at rapid only to a millimetre over its R
/// plane, and at the drilling's feed from there, is a cycle from where the
/// rapid ends: the cycle rapids no further than the path does.
#[test]
fn a_cycle_rapids_no_lower_than_its_path() {
    let mut profile = Profile::builtin("masso").unwrap().unwrap();
    profile.drill_cycles = true;
    let spec = drilling(None, None);
    let path = fed_down(&drilled(None), 250.0);
    let text = post(&path, &spec, &profile);
    assert!(text.contains("X10. Y10. Z-1.5 R8."), "{text}");
    assert!(!text.contains("R7."), "{text}");
    check(&text, &path, &spec, &profile).unwrap();
    // Posted from R7, as the drilling's own R plane, it rapids where the
    // path feeds.
    let low = text.replace("R8.", "R7.");
    assert!(check(&low, &path, &spec, &profile).is_err(), "{low}");
}

/// Operations for one program (decision 0074): the fixture with tool 3 and
/// flood coolant; the arcs with another tool, dry; the fixture with that tool
/// at another speed; again at the same speed, with mist; again turning the
/// other way; and the fixture with the first tool again, all in `units`.
fn several(units: ProgramUnits) -> Vec<(Toolpath, ProgramSpec)> {
    use SpindleDirection::{Clockwise, CounterClockwise};
    let first = ProgramSpec { units, ..spec() };
    let fine = |op_name: &str, rpm: u32, coolant: Coolant, spin: SpindleDirection| ProgramSpec {
        op_name: op_name.into(),
        tool: 5,
        tool_comment: "3mm flat".into(),
        rpm,
        coolant,
        spin,
        ..first.clone()
    };
    vec![
        (fixture(), first.clone()),
        (arcs(), fine("arcs", 16000, Coolant::Off, Clockwise)),
        (fixture(), fine("slower", 12000, Coolant::Off, Clockwise)),
        (fixture(), fine("misted", 12000, Coolant::Mist, Clockwise)),
        (
            fixture(),
            fine("backwards", 12000, Coolant::Off, CounterClockwise),
        ),
        (
            fixture(),
            ProgramSpec {
                op_name: "last".into(),
                ..first
            },
        ),
    ]
}

/// `ops` as one program for `profile`.
fn one(ops: &[(Toolpath, ProgramSpec)], profile: &Profile) -> String {
    let parts: Vec<(&Toolpath, &ProgramSpec)> = ops.iter().map(|(p, s)| (p, s)).collect();
    render(&lower_all(&parts).unwrap(), profile, "one", BUILD)
        .unwrap()
        .0
}

/// `text` read back against `ops`, as one program.
fn check_one(text: &str, ops: &[(Toolpath, ProgramSpec)], profile: &Profile) -> Result<(), String> {
    let parts: Vec<(&Toolpath, &ProgramSpec)> = ops.iter().map(|(p, s)| (p, s)).collect();
    check_all(text, &parts, profile).map_err(|p| p.to_string())
}

/// One program of several operations, other tools and the same, reads back to
/// each of them, for every profile set every way, in both units: but for a
/// profile with no safe retract, which has nothing to take the tool clear
/// between two operations, and is refused for it; and for a profile with no
/// tool change, where the second tool is never put in, and only the
/// operations of one tool read back.
#[test]
fn one_program_of_several_reads_back_to_each() {
    for (name, profile) in profiles() {
        for units in [ProgramUnits::Mm, ProgramUnits::Inch] {
            let ops = several(units);
            let text = one(&ops, &profile);
            let read = check_one(&text, &ops, &profile);
            if profile.tool_change == ToolChangeStyle::None {
                let Err(p) = read else {
                    panic!("one program of two tools for {name} read back:\n{text}");
                };
                assert!(p.contains("before tool 5 is in"), "{name}: {p}\n{text}");
                // The four of tool 5 alone.
                let same = &ops[1..5];
                let text = one(same, &profile);
                let read = check_one(&text, same, &profile);
                assert_eq!(
                    read.is_ok(),
                    !profile.safe_retract.is_empty(),
                    "one program of one tool for {name} in {units:?}: {read:?}\n{text}"
                );
            } else if profile.safe_retract.is_empty() {
                let Err(p) = read else {
                    panic!("one program for {name} with no safe retract read back:\n{text}");
                };
                assert!(p.contains("between two operations"), "{name}: {p}\n{text}");
            } else if let Err(p) = read {
                panic!("one program for {name} in {units:?} does not read back: {p}\n{text}");
            } else {
                let parts: Vec<(&Toolpath, &ProgramSpec)> =
                    ops.iter().map(|(p, s)| (p, s)).collect();
                let (traced, from) = traced(&parts, &profile, "one");
                assert_eq!(traced, text, "{name} in {units:?}: another text");
                if let Err(p) = check_traced(&text, &parts, &profile, &from) {
                    panic!("one program for {name} in {units:?}: a line's source is wrong: {p}");
                }
            }
        }
    }
}

/// `text` with the `n`th line (from one) that reads `line`, its block number
/// aside, made `with`, or taken out.
fn with_line(text: &str, line: &str, n: usize, with: Option<&str>) -> String {
    let bare = |l: &str| -> String {
        match l.split_once(' ') {
            Some((w, rest))
                if w.len() > 1
                    && w.starts_with('N')
                    && w[1..].chars().all(|c| c.is_ascii_digit()) =>
            {
                rest.to_string()
            }
            _ => l.to_string(),
        }
    };
    let mut seen = 0;
    let mut out = String::new();
    for l in text.lines() {
        if bare(l) == line {
            seen += 1;
            if seen == n {
                if let Some(w) = with {
                    out.push_str(w);
                    out.push('\n');
                }
                continue;
            }
        }
        out.push_str(l);
        out.push('\n');
    }
    assert!(seen >= n, "no {n}th {line:?} in:\n{text}");
    out
}

/// Faults between two operations of one program are caught, and said.
#[test]
fn faults_between_operations_are_caught() {
    let profile = Profile::builtin("masso").unwrap().unwrap();
    let ops = several(ProgramUnits::Mm);
    let text = one(&ops, &profile);
    check_one(&text, &ops, &profile).unwrap();
    let faults: &[(&str, usize, Option<&str>, &str)] = &[
        // Not raised before the second tool comes down: the first retract is
        // the first operation's own, before its tool change.
        (
            "G28 G91 Z0",
            2,
            None,
            "goes across between two operations below the top of its travel",
        ),
        // Not raised between two operations of the same tool.
        (
            "G28 G91 Z0",
            3,
            None,
            "goes across between two operations below the top of its travel",
        ),
        // The second tool not changed to.
        ("T5 M6", 1, None, "before tool 5 is in"),
        // The same tool not set to its new speed, nor its coolant turned on.
        ("S12000 M3", 1, None, "before the spindle turns"),
        ("M7", 1, None, "coolant not Mist"),
        // Turned the other way without stopping first.
        ("M5", 3, None, "the other way without stopping it"),
        // The first tool not changed back to.
        ("T3 M6", 2, None, "before tool 3 is in"),
    ];
    for &(line, n, with, said) in faults {
        let broken = with_line(&text, line, n, with);
        match check_one(&broken, &ops, &profile) {
            Ok(()) => panic!("{line:?} ({n}) made {with:?} was not caught:\n{broken}"),
            Err(p) => assert!(
                p.contains(said),
                "{line:?} ({n}) made {with:?} was caught as {p:?}, not {said:?}\n{broken}"
            ),
        }
    }
}
