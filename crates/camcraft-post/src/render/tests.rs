use super::*;

/// The build the tests' programs are posted by.
const BUILD: &str = "1.2.3+0123abc";

/// A program named with a comment's delimiters in it cannot end the
/// header's comment early, nor start a block with a newline.
#[test]
fn a_program_name_stays_inside_its_comment() {
    let p = Profile::builtin("masso").unwrap().unwrap();
    let (text, _) = render(&[], &p, "bracket (rev B)\nM3", BUILD).unwrap();
    let first = text.lines().find(|l| l.contains("bracket")).unwrap();
    assert!(first.contains("bracket [rev B] M3"), "{first}");
    assert!(!text.lines().any(|l| l.trim() == "M3"), "{text}");
}
use crate::op::ProgramSpec;
use camcraft_toolpath::path::toolpath::{MoveRole, Toolpath};
use glam::dvec3;

/// The Masso profile written plainly: every digit, no line numbers, so the
/// tests read the renderer's decisions rather than its dialect.
fn masso() -> Profile {
    let mut p = Profile::builtin("masso").unwrap().unwrap();
    p.format.strip_trailing_zeros = false;
    p.numbering.enabled = false;
    p
}

/// The Masso profile as it is shipped numbers blocks in fives from N10,
/// comments not, and writes numbers without their trailing zeros but with
/// their point.
#[test]
fn masso_numbers_blocks_and_keeps_points() {
    let p = Profile::builtin("masso").unwrap().unwrap();
    let g = program(&p);
    let lines: Vec<&str> = g.lines().collect();
    assert_eq!(lines[0], "(test)", "{g}");
    assert_eq!(lines[2], "N10 G90 G94 G17", "{g}");
    assert_eq!(lines[3], "N15 G21", "{g}");
    assert!(g.contains("G0 X0. Y0."), "{g}");
    assert!(g.contains(" Z10.\n"), "{g}");
    assert!(g.contains("X10. F1200."), "{g}");
    assert!(
        lines
            .iter()
            .filter(|l| l.starts_with('('))
            .all(|l| !l.contains('N')),
        "{g}"
    );
}

/// The Avid profile writes as Avid CNC's own post does: across after the
/// change, then down taking up the tool's length offset; Z home before the
/// change and at the end, then over the work origin.
#[test]
fn centroid_avid_writes_as_avids_post_does() {
    let p = Profile::builtin("centroid-avid").unwrap().unwrap();
    let g = program(&p);
    let lines: Vec<&str> = g.lines().collect();
    assert_eq!(
        lines.get(..4),
        Some(
            &[
                "(TEST)",
                "(CAMCRAFT 1.2.3 0123ABC)",
                "G90 G94 G40 G49 G17",
                "G21",
            ][..]
        ),
        "{g}"
    );
    let change = lines.iter().position(|l| *l == "T1 M6").unwrap();
    assert_eq!(lines.get(change - 1), Some(&"G53 G0 Z0"), "{g}");
    assert_eq!(
        lines.get(change + 1..change + 5),
        Some(&["G54", "S18000 M3", "G0 X0 Y0", "G43 Z10 H1"][..]),
        "{g}"
    );
    assert!(g.contains("\nG1 Z0 F300\nX10 F1200\n"), "{g}");
    assert_eq!(g.matches("G43").count(), 1, "{g}");
    let tail: Vec<&str> = lines.iter().rev().take(4).copied().collect();
    assert_eq!(tail, ["M30", "G0 X0 Y0", "G53 G0 Z0", "M5"], "{g}");
}

/// Without a safe retract, the length offset is taken up with the first move,
/// which is the one down (or up) to the crossing height; whatever the first
/// move is, it is taken up once. Profiles that do not ask for it never get it.
#[test]
fn a_length_offset_rides_on_the_first_z() {
    let mut p = Profile::builtin("centroid-avid").unwrap().unwrap();
    p.safe_retract.clear();
    let g = program(&p);
    let first = g.lines().position(|l| l.starts_with("G0")).unwrap();
    assert_eq!(
        g.lines().skip(first).take(2).collect::<Vec<_>>(),
        ["G0 G43 Z10 H1", "X0 Y0"],
        "{g}"
    );

    let mut t = Toolpath::new();
    t.feed_to(dvec3(1.0, 2.0, 3.0), MoveRole::Plunge, 300.0)
        .unwrap();
    t.feed_to(dvec3(1.0, 2.0, 0.0), MoveRole::Plunge, 300.0)
        .unwrap();
    let ops = crate::op::lower(&t, &ProgramSpec::default()).unwrap();
    let (g, _) = render(&ops, &p, "t", BUILD).unwrap();
    assert!(g.contains("\nG1 G43 X1 Y2 Z3 H1 F300\nZ0\n"), "{g}");

    assert!(!program(&masso()).contains("G43"));
}

/// In inches, every length and feed is converted, and the program says G20.
#[test]
fn inches_convert_every_length_and_feed() {
    let p = Profile::builtin("masso-inch").unwrap().unwrap();
    let spec = ProgramSpec {
        units: ProgramUnits::Inch,
        ..ProgramSpec::default()
    };
    let mut t = Toolpath::new();
    t.rapid_to(dvec3(25.4, 50.8, 12.7)).unwrap();
    t.feed_to(dvec3(25.4, 50.8, 0.0), MoveRole::Plunge, 254.0)
        .unwrap();
    t.arc_to(
        dvec3(25.4 + 12.7, 50.8 + 12.7, 0.0),
        Arc {
            centre: dvec3(25.4, 50.8 + 12.7, 0.0),
            axis: DVec3::Z,
            sweep: FRAC_PI_2,
        },
        MoveRole::Cut,
        3810.0,
    )
    .unwrap();
    let ops = crate::op::lower(&t, &spec).unwrap();
    let (g, _) = render(&ops, &p, "t", BUILD).unwrap();
    assert!(g.contains(" G20\n"), "{g}");
    assert!(g.contains("G0 X1. Y2."), "{g}");
    assert!(g.contains("G1 Z0. F10."), "{g}");
    assert!(g.contains("G3 X1.5 Y2.5 I0. J0.5 F150."), "{g}");
}

/// A cutting feed whose word would be nought is refused, not written as F0,
/// in every profile: 0.4 mm/min to GRBL's whole mm/min, and 0.1 mm/min,
/// 0.0039 in/min, to an inch profile's hundredth of an inch a minute. 0.6
/// mm/min to GRBL is F1; in inches 1 mm/min is F0.04 and 3 mm/min F0.12.
#[test]
fn a_feed_written_as_nought_is_refused() {
    let feed = |mm_per_min: f64, profile: &str, units: ProgramUnits| {
        let spec = ProgramSpec {
            units,
            ..ProgramSpec::default()
        };
        let mut t = Toolpath::new();
        t.rapid_to(dvec3(0.0, 0.0, 10.0)).unwrap();
        t.feed_to(dvec3(0.0, 0.0, 0.0), MoveRole::Plunge, mm_per_min)
            .unwrap();
        let ops = crate::op::lower(&t, &spec).unwrap();
        let p = Profile::builtin(profile).unwrap().unwrap();
        render(&ops, &p, "t", BUILD).map(|(g, _)| g)
    };
    assert_eq!(
        feed(0.4, "grbl", ProgramUnits::Mm),
        Err(RenderError::ZeroFeed { feed: 0.4 })
    );
    assert!(
        feed(0.6, "grbl", ProgramUnits::Mm)
            .unwrap()
            .contains(" F1\n")
    );
    for inch in ["masso-inch", "cutcontrol-inch", "centroid-avid-inch"] {
        assert_eq!(
            feed(0.1, inch, ProgramUnits::Inch),
            Err(RenderError::ZeroFeed { feed: 0.1 }),
            "{inch}"
        );
        let g = feed(1.0, inch, ProgramUnits::Inch).unwrap();
        assert!(g.contains(" F0.04"), "{inch}: {g}");
        let g = feed(3.0, inch, ProgramUnits::Inch).unwrap();
        assert!(g.contains(" F0.12"), "{inch}: {g}");
    }
}

fn path() -> Toolpath {
    let mut t = Toolpath::new();
    t.rapid_to(dvec3(0.0, 0.0, 10.0)).unwrap();
    t.feed_to(dvec3(0.0, 0.0, 0.0), MoveRole::Plunge, 300.0)
        .unwrap();
    t.feed_to(dvec3(10.0, 0.0, 0.0), MoveRole::Cut, 1200.0)
        .unwrap();
    t.feed_to(dvec3(10.0, 5.0, 0.0), MoveRole::Cut, 1200.0)
        .unwrap();
    t
}

fn program(p: &Profile) -> String {
    let ops = crate::op::lower(&path(), &ProgramSpec::default()).unwrap();
    render(&ops, p, "test", BUILD).unwrap().0
}

#[test]
fn writes_a_recognisable_program() {
    let g = program(&masso());
    assert!(g.contains("G21"), "units missing:\n{g}");
    assert!(g.contains("G54"));
    assert!(g.contains("M3"));
    assert!(g.contains("M5"));
    assert!(g.contains("M30"));
    assert!(g.contains("G0"));
    assert!(g.contains("G1"));
}

/// The tool goes up clear before the tool change, and the first move after
/// it goes across at that height and then down: never
/// diagonally from wherever the change left it. It states every word, as the
/// machine has no remembered position to suppress against.
#[test]
fn the_first_move_goes_across_then_down() {
    let g = program(&masso());
    let lines: Vec<&str> = g.lines().collect();
    let at = |text: &str| lines.iter().position(|l| *l == text);
    let (Some(up), Some(change)) = (at("G28 G91 Z0"), at("T1 M6")) else {
        panic!("no safe retract before the tool change:\n{g}");
    };
    assert!(up < change, "{g}");
    let first = lines
        .iter()
        .position(|l| l.starts_with("G0"))
        .expect("a rapid should be present");
    assert_eq!(
        lines.get(first..first + 2),
        Some(&["G0 X0.000 Y0.000", "Z10.000"][..]),
        "{g}"
    );
}

/// Without a safe retract the height is unknown, so the first move rises (or
/// falls) to the height the path crosses at before it goes across.
#[test]
fn unraised_the_first_move_goes_to_its_height_first() {
    let mut p = masso();
    p.safe_retract.clear();
    let g = program(&p);
    let lines: Vec<&str> = g.lines().collect();
    let first = lines.iter().position(|l| l.starts_with("G0")).unwrap();
    assert_eq!(
        lines.get(first..first + 2),
        Some(&["G0 Z10.000", "X0.000 Y0.000"][..]),
        "{g}"
    );
}

/// The program ends with the tool raised and the machine home across, after
/// the spindle stops.
#[test]
fn the_program_ends_raised_and_home() {
    let g = program(&masso());
    let tail: Vec<&str> = g.lines().rev().take(6).collect();
    assert_eq!(
        tail,
        ["M30", "G90", "G28 G91 X0 Y0", "G90", "G28 G91 Z0", "M5"],
        "{g}"
    );
}

/// Suppression is the point of modal output, so it must actually happen.
#[test]
fn unchanged_axes_are_suppressed() {
    let g = program(&masso());
    // Cutting from (0,0,0) to (10,0,0) changes only X.
    let cut = g
        .lines()
        .find(|l| l.contains("X10.000"))
        .expect("the cut should be present");
    assert!(
        !cut.contains('Y'),
        "Y was unchanged and should be gone: {cut}"
    );
    assert!(
        !cut.contains('Z'),
        "Z was unchanged and should be gone: {cut}"
    );
}

/// The feed is stated once and then inherited.
#[test]
fn repeated_feeds_are_suppressed() {
    let g = program(&masso());
    assert_eq!(
        g.matches("F1200.0").count(),
        1,
        "the cutting feed should be stated once:\n{g}"
    );
}

/// A motion word is only omitted when the mode genuinely carries over.
#[test]
fn motion_mode_is_restated_when_it_changes() {
    let g = program(&masso());
    let motion: Vec<&str> = g
        .lines()
        .filter(|l| l.starts_with("G0") || l.starts_with("G1"))
        .collect();
    assert!(motion.len() >= 2, "expected both a rapid and a feed");
    assert!(motion.iter().any(|l| l.starts_with("G0")));
    assert!(motion.iter().any(|l| l.starts_with("G1")));
}

/// The two profiles must actually differ, or the abstraction is decoration.
#[test]
fn the_two_dialects_differ() {
    let m = program(&masso());
    let g = program(&Profile::builtin("grbl").unwrap().unwrap());
    assert_ne!(m, g, "masso and grbl produced identical output");
    assert!(m.contains("M6"), "masso uses a tool changer");
    assert!(g.contains("M0"), "grbl pauses for a manual change");
    assert!(g.contains("X10 "), "grbl strips trailing zeros:\n{g}");
}

/// Canned cycles render every word.
#[test]
fn cycles_render() {
    let ops = vec![
        Op::Units(ProgramUnits::Mm),
        Op::Rapid {
            to: dvec3(0.0, 0.0, 0.0),
        },
        Op::Cycle {
            kind: CycleKind::Peck,
            at: glam::dvec2(1.0, 2.0),
            depth: -5.0,
            retract: 2.0,
            peck: Some(1.0),
            dwell: None,
            feed: 200.0,
        },
    ];
    let (g, _) = render(&ops, &masso(), "t", BUILD).unwrap();
    assert!(g.contains("G83"), "peck cycle missing:\n{g}");
    assert!(g.contains("Q1.000"));
    assert!(
        g.contains("X1.000 Y2.000"),
        "the hole's place missing:\n{g}"
    );
}

/// A dwell is written in seconds to the millisecond, not to the feed's
/// places: a quarter second is not a fifth; and in whole milliseconds on a
/// control that reads them so, as Masso does.
#[test]
fn a_dwell_is_to_the_millisecond() {
    let ops = vec![
        Op::Units(ProgramUnits::Mm),
        Op::Rapid {
            to: dvec3(0.0, 0.0, 0.0),
        },
        Op::Cycle {
            kind: CycleKind::DrillDwell,
            at: glam::dvec2(1.0, 2.0),
            depth: -5.0,
            retract: 2.0,
            peck: None,
            dwell: Some(0.25),
            feed: 200.0,
        },
    ];
    let mut p = Profile::builtin("masso").unwrap().unwrap();
    p.drill_cycles = true;
    let (g, _) = render(&ops, &p, "t", BUILD).unwrap();
    assert!(g.contains(" P250 F200."), "{g}");
    p.dwell_in_milliseconds = false;
    let (g, _) = render(&ops, &p, "t", BUILD).unwrap();
    assert!(g.contains(" P0.25 F200."), "{g}");
}

/// Masso reads a dwell in milliseconds, a whole number; every other
/// built-in profile's control in seconds.
#[test]
fn a_dwell_in_each_controls_units() {
    for name in Profile::builtin_names() {
        let p = Profile::builtin(name).unwrap().unwrap();
        let masso = name.starts_with("masso");
        assert_eq!(p.dwell_in_milliseconds, masso, "{name}");
        if masso {
            assert_eq!(p.seconds(0.5), "500", "{name}");
            assert_eq!(p.seconds(1.2346), "1235", "{name}");
        } else {
            assert_eq!(p.seconds(0.5).parse::<f64>().unwrap(), 0.5, "{name}");
            assert_eq!(p.seconds(1.2346).parse::<f64>().unwrap(), 1.235, "{name}");
        }
    }
}

/// After a rapid to `from`, each arc, or a straight feed where there is none,
/// in the profile's units.
fn arc_program(p: &Profile, from: DVec3, arcs: &[(DVec3, Option<Arc>)]) -> String {
    let role = camcraft_toolpath::path::toolpath::MoveRole::Cut;
    let mut ops = vec![Op::Units(p.units), Op::Rapid { to: from }];
    for (to, arc) in arcs {
        ops.push(match arc {
            Some(arc) => Op::Arc {
                to: *to,
                arc: *arc,
                feed: 600.0,
                role,
            },
            None => Op::Feed {
                to: *to,
                feed: 600.0,
                role,
            },
        });
    }
    ops.push(Op::SpindleOff);
    let (g, _) = render(&ops, p, "t", BUILD).unwrap();
    g.lines()
        .skip_while(|l| !l.starts_with("G0"))
        .skip(2)
        .map(str::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

/// A profile's lead onto the lego contour, in inches: down a quarter turn in
/// the YZ plane, then along the XY plane, which is selected again.
#[test]
fn a_vertical_lead_selects_its_plane_and_the_level_one_again() {
    let inch = |x: f64, y: f64, z: f64| dvec3(x, y, z) * 25.4;
    let down = Arc {
        centre: inch(4.86, 0.825, 0.065),
        axis: DVec3::X,
        sweep: FRAC_PI_2,
    };
    let on = Arc {
        centre: inch(4.835, 0.85, 0.04),
        axis: DVec3::Z,
        sweep: FRAC_PI_2,
    };
    let mut p = masso();
    p.units = ProgramUnits::Inch;
    p.format.inch_axis_decimals = 3;
    let g = arc_program(
        &p,
        inch(4.86, 0.8, 0.065),
        &[
            (inch(4.86, 0.825, 0.04), Some(down)),
            (inch(4.86, 0.85, 0.04), None),
            (inch(4.835, 0.875, 0.04), Some(on)),
        ],
    );
    let lines: Vec<&str> = g.lines().collect();
    assert_eq!(
        lines[..3],
        [
            "G19 G3 Y0.825 Z0.040 J0.025 K0.000 F23.6",
            "G1 Y0.850",
            "G17 G3 X4.835 Y0.875 I-0.025 J0.000",
        ],
        "{g}"
    );
}

/// A helix is an arc in the XY plane that moves along Z; a full turn is
/// written as two halves, which cannot be misread as no turn at all.
#[test]
fn a_helix_is_written_in_halves() {
    let turn = Arc {
        centre: dvec3(0.0, 0.0, 5.0),
        axis: DVec3::Z,
        sweep: -std::f64::consts::TAU,
    };
    let g = arc_program(
        &masso(),
        dvec3(2.0, 0.0, 5.0),
        &[(dvec3(2.0, 0.0, 4.0), Some(turn))],
    );
    let lines: Vec<&str> = g.lines().collect();
    assert_eq!(
        lines[..2],
        [
            "G17 G2 X-2.000 Y0.000 Z4.500 I-2.000 J0.000 F600.0",
            "G2 X2.000 Y0.000 Z4.000 I2.000 J0.000",
        ],
        "{g}"
    );
}

/// Each arc's ends, as written, are as far from its centre as written as the
/// NIST RS274/NGC reference and a GRBL control ask: within 0.004 mm, under
/// the 0.005 mm either refuses. In inches, centre words each rounded by itself
/// left about one small arc in four thousand past that, and the control stops
/// the program at one (error 33).
#[test]
fn an_arcs_ends_as_written_are_equally_far_from_its_centre() {
    let word = |line: &str, letter: char| -> Option<f64> {
        let w = line.split(' ').find_map(|w| w.strip_prefix(letter))?;
        Some(w.parse().unwrap())
    };
    for name in Profile::builtin_names() {
        let p = Profile::builtin(name).unwrap().unwrap();
        let inches = p.units == ProgramUnits::Inch;
        let scale = if inches { 25.4 } else { 1.0 };
        let mut arcs = 0;
        for k in 0..20_000 {
            // Places, radii from 0.5 to 6 mm and sweeps spread evenly, the
            // same every run.
            let k = f64::from(k);
            let part = |by: f64| (k * by).fract();
            let centre = dvec3(50.0 * part(0.618_034), 50.0 * part(0.414_214), -1.0);
            let radius = 0.5 + 5.5 * part(0.732_051);
            let (start, sweep) = (
                std::f64::consts::TAU * part(0.236_068),
                0.6 + 2.5 * part(0.302_776),
            );
            let at = |a: f64| centre + dvec3(radius * a.cos(), radius * a.sin(), 0.0);
            let arc = Arc {
                centre,
                axis: DVec3::Z,
                sweep,
            };
            let from = at(start);
            let ops = [
                Op::Units(p.units),
                Op::Rapid { to: from },
                Op::Arc {
                    to: at(start + sweep),
                    arc,
                    feed: 600.0,
                    role: camcraft_toolpath::path::toolpath::MoveRole::Cut,
                },
                Op::SpindleOff,
            ];
            let (g, _) = render(&ops, &p, "t", BUILD).unwrap();
            let Some(line) = g.lines().find(|l| l.contains("G3 ")) else {
                continue;
            };
            arcs += 1;
            let read = |v: f64| p.length(v, inches).parse::<f64>().unwrap();
            let (i, j) = (word(line, 'I').unwrap(), word(line, 'J').unwrap());
            // A word is left out where it is as it was.
            let end = (
                word(line, 'X').map_or(0.0, |x| x - read(from.x)) - i,
                word(line, 'Y').map_or(0.0, |y| y - read(from.y)) - j,
            );
            let apart = (end.0.hypot(end.1) - i.hypot(j)).abs() * scale;
            assert!(apart <= 0.004 + 1e-9, "{name}: {apart}: {line}");
            // And its centre is where it was, across the arc.
            let middle = at(start + sweep / 2.0) - from;
            let from_middle = (middle.x - i * scale).hypot(middle.y - j * scale);
            assert!((from_middle - radius).abs() < 0.01, "{name}: {line}");
        }
        assert!(arcs > 15_000, "{name}: {arcs}");
    }
}

/// For a control that cuts no helix as one block, a helix entry is written
/// as straight moves along it, each corner on the helix and each chord's
/// middle within 0.002 mm of it, rounding aside; a level arc is still an arc.
#[test]
fn a_helix_is_written_straight_where_the_control_cuts_none() {
    let p = Profile::builtin("cutcontrol").unwrap().unwrap();
    let (centre, r) = (dvec3(0.0, 0.0, 5.0), 3.0);
    let turn = Arc {
        centre,
        axis: DVec3::Z,
        sweep: -std::f64::consts::TAU,
    };
    let level = Arc {
        centre: dvec3(0.0, 0.0, 4.0),
        axis: DVec3::Z,
        sweep: std::f64::consts::PI,
    };
    let from = dvec3(r, 0.0, 5.0);
    let g = arc_program(
        &p,
        from,
        &[
            (dvec3(r, 0.0, 4.0), Some(turn)),
            (dvec3(-r, 0.0, 4.0), Some(level)),
        ],
    );
    let lines: Vec<&str> = g.lines().collect();
    let straight = lines.iter().take_while(|l| !l.contains("G3")).count();
    assert!(
        straight > 80 && lines[..straight].iter().all(|l| !l.contains("G2")),
        "{g}"
    );
    assert_eq!(lines[straight], "G17 G3 X-3 Y0 I-3 J0", "{g}");
    // Where each straight move ends, read back: on the helix, within
    // rounding, its middle within 0.002 mm of it and rounding.
    let steps = crate::readback::read(&format!("G21 G90\nG0 X3 Y0 Z5\n{g}")).unwrap();
    let ends: Vec<DVec3> = steps
        .iter()
        .filter_map(|s| match &s.action {
            crate::readback::Action::Move(m) => match m.to {
                [Some(x), Some(y), Some(z)] => Some(dvec3(x, y, z)),
                _ => None,
            },
            _ => None,
        })
        .take(straight + 1)
        .collect();
    let rounding = 0.0005 * 3.0_f64.sqrt();
    let off_helix = |q: DVec3| {
        let flat = (q - centre).truncate();
        // The height the helix has at this angle round, clockwise from +X,
        // in its one turn: at its start and its end, the angle is the same.
        let mut turned = -flat.y.atan2(flat.x);
        if turned < 0.0 {
            turned += std::f64::consts::TAU;
        }
        let z = 5.0 - turned / std::f64::consts::TAU;
        let dz = (q.z - z).abs().min((q.z - (z - 1.0)).abs());
        (flat.length() - r).abs().max(dz)
    };
    for w in ends.windows(2) {
        let (a, b) = (w[0], w[1]);
        assert!(off_helix(b) <= rounding + 1e-9, "{b} is off the helix");
        let mid = (a + b) / 2.0;
        assert!(
            (mid - centre).truncate().length() >= r - STRAIGHTENED - rounding,
            "the chord to {b} strays more than {STRAIGHTENED} mm inside the helix"
        );
    }
}

/// For a control with no tool change the tool change is a comment saying
/// which tool to fit and zero, with no `T` word and no stop.
#[test]
fn no_tool_change_is_a_comment() {
    let p = Profile::builtin("cutcontrol").unwrap().unwrap();
    let ops = [
        Op::Units(ProgramUnits::Mm),
        Op::SpindleOff,
        Op::SafeRetract,
        Op::ToolChange {
            tool: 3,
            comment: "6mm flat (carbide)".into(),
        },
        Op::WorkOffset(54),
        Op::SpindleOn {
            rpm: 8000,
            dir: SpindleDirection::Clockwise,
        },
        Op::Rapid {
            to: dvec3(1.0, 2.0, 10.0),
        },
        Op::SpindleOff,
        Op::SafeRetract,
        Op::ProgramEnd,
    ];
    let (g, _) = render(&ops, &p, "t", BUILD).unwrap();
    let lines: Vec<&str> = g.lines().collect();
    assert_eq!(
        lines[3..],
        [
            "G21",
            "M5",
            "G53 G0 Z0",
            "(fit tool 3 and zero it before starting: 6mm flat [carbide])",
            "G54",
            "S8000 M3",
            "G0 X1 Y2",
            "Z10",
            "M5",
            "G53 G0 Z0",
            "M9",
        ],
        "{g}"
    );
}

/// An arc about Y is in the XZ plane, and one that left another plane in
/// force is put back to XY before the spindle stops.
#[test]
fn the_xz_plane_and_back() {
    // Clockwise about +Y from above the centre to its +X side: +Z turns to
    // +X under a positive turn about Y, so this is counter-clockwise, G3.
    let a = Arc {
        centre: DVec3::ZERO,
        axis: DVec3::Y,
        sweep: FRAC_PI_2,
    };
    let g = arc_program(
        &masso(),
        dvec3(0.0, 0.0, 1.0),
        &[(dvec3(1.0, 0.0, 0.0), Some(a))],
    );
    let lines: Vec<&str> = g.lines().collect();
    assert_eq!(
        lines[0], "G18 G3 X1.000 Z0.000 I0.000 K-1.000 F600.0",
        "{g}"
    );
    assert_eq!(lines[1..3], ["G17", "M5"], "{g}");
}

/// With radii, no piece is over a quarter turn, whose radius would need a
/// sign to say which way round.
#[test]
fn radius_arcs_are_quarter_turns_at_most() {
    let mut p = masso();
    p.arc_style = ArcStyle::R;
    let half = Arc {
        centre: DVec3::ZERO,
        axis: DVec3::Z,
        sweep: PI,
    };
    let g = arc_program(
        &p,
        dvec3(3.0, 0.0, 0.0),
        &[(dvec3(-3.0, 0.0, 0.0), Some(half))],
    );
    let arcs: Vec<&str> = g.lines().filter(|l| l.contains("G3")).collect();
    assert_eq!(arcs.len(), 2, "{g}");
    assert!(
        arcs[0].contains("X0.000 Y3.000") && arcs[0].ends_with("R3.000 F600.0"),
        "{g}"
    );
}

/// Raw text is a hole in the renderer's knowledge; suppressing against stale
/// state afterwards could omit a word the machine now needs.
#[test]
fn raw_text_resets_modal_state() {
    let ops = vec![
        Op::Rapid {
            to: dvec3(1.0, 2.0, 3.0),
        },
        Op::Raw("G53 G0 Z0".into()),
        Op::Rapid {
            to: dvec3(1.0, 2.0, 3.0),
        },
    ];
    let (g, _) = render(&ops, &masso(), "t", BUILD).unwrap();
    let after: String = g
        .lines()
        .skip_while(|l| *l != "G53 G0 Z0")
        .skip(1)
        .collect();
    for axis in ['X', 'Y', 'Z'] {
        assert!(after.contains(axis), "{axis} not restated:\n{g}");
    }
}

/// A move to where the machine already is produces nothing at all.
#[test]
fn a_move_to_the_current_position_emits_nothing() {
    let ops = vec![
        Op::Rapid {
            to: dvec3(1.0, 2.0, 3.0),
        },
        Op::Rapid {
            to: dvec3(1.0, 2.0, 3.0),
        },
    ];
    let (g, report) = render(&ops, &masso(), "t", BUILD).unwrap();
    // The first, from nowhere known, is two blocks: down, then across.
    assert_eq!(report.motion_blocks, 2, "the second move is a no-op:\n{g}");
}

/// Masso's block numbers never pass five digits: after N99995, the last of
/// its series under 100000, they start again from N10, and the program reads
/// back to the same moves as the same program unnumbered.
#[test]
fn masso_block_numbers_start_again_after_n99995() {
    let numbered = Profile::builtin("masso").unwrap().unwrap();
    let mut plain = numbered.clone();
    plain.numbering.enabled = false;
    let mut ops = vec![
        Op::Units(numbered.units),
        Op::Rapid {
            to: dvec3(0.0, 0.0, 5.0),
        },
    ];
    // Enough blocks to go past the series: 25,000 short cuts.
    for i in 1..=25_000_u32 {
        let x = f64::from(i % 2) * 10.0;
        let y = f64::from(i) * 0.01;
        ops.push(Op::Feed {
            to: dvec3(x, y, 0.0),
            feed: 1000.0,
            role: MoveRole::Cut,
        });
    }
    let (text, _) = render(&ops, &numbered, "t", BUILD).unwrap();
    let numbers: Vec<u32> = text
        .lines()
        .filter_map(|l| l.strip_prefix('N')?.split(' ').next()?.parse().ok())
        .collect();
    assert_eq!(
        numbers.iter().max(),
        Some(&99_995),
        "a number past five digits"
    );
    let wrap = numbers.iter().position(|&n| n == 99_995).unwrap();
    assert_eq!(numbers[wrap + 1], 10, "starts again from N10");
    assert_eq!(numbers[wrap + 2], 15);
    assert_eq!(numbers.iter().filter(|&&n| n == 99_995).count(), 1);

    let moves = |t: &str| -> Vec<crate::readback::Motion> {
        crate::readback::read(t)
            .unwrap()
            .into_iter()
            .filter_map(|s| match s.action {
                crate::readback::Action::Move(m) => Some(m),
                _ => None,
            })
            .collect()
    };
    let (unnumbered, _) = render(&ops, &plain, "t", BUILD).unwrap();
    let (a, b) = (moves(&text), moves(&unnumbered));
    assert!(a.len() > 25_000);
    assert_eq!(a, b, "read back otherwise numbered");
}

/// A profile's highest block number may not be below its first.
#[test]
fn a_highest_block_number_below_the_first_is_refused() {
    let text =
        include_str!("../../profiles/masso.toml").replace("highest   = 99999", "highest   = 5");
    assert!(Profile::from_toml(&text).is_err());
}

/// A straight move after an arc to where the arc ended, at another feed or
/// the same, writes no block: no bare `G1`, nor `G1 F…` with no axis. The
/// next move says the motion and the feed itself, since the machine was told
/// neither.
#[test]
fn a_move_of_no_length_after_an_arc_writes_no_block() {
    let p = masso();
    let role = MoveRole::Cut;
    let end = dvec3(10.0, 10.0, 0.0);
    let ops = vec![
        Op::Units(p.units),
        Op::Rapid {
            to: dvec3(0.0, 10.0, 0.0),
        },
        Op::Arc {
            to: end,
            arc: Arc {
                centre: dvec3(5.0, 10.0, 0.0),
                axis: glam::DVec3::Z,
                sweep: -std::f64::consts::PI,
            },
            feed: 600.0,
            role,
        },
        Op::Feed {
            to: end + dvec3(0.0, 0.0, 1.0e-5),
            feed: 900.0,
            role,
        },
        Op::Feed {
            to: end,
            feed: 600.0,
            role,
        },
        Op::Feed {
            to: dvec3(10.0, 20.0, 0.0),
            feed: 900.0,
            role,
        },
    ];
    let (g, _) = render(&ops, &p, "t", BUILD).unwrap();
    let after: Vec<&str> = g.lines().skip_while(|l| !l.contains("G2 ")).collect();
    assert_eq!(after[1], "G1 Y20.000 F900.0", "{g}");
    assert!(
        !g.lines().any(|l| l
            .split_whitespace()
            .all(|w| w.starts_with('G') || w.starts_with('F'))
            && l.starts_with("G1")),
        "{g}"
    );
}

/// Every built-in profile names the build on the header's second line, under
/// the program's name: as given where its comments hold a `+`, and in capitals
/// with a space for the `+` where they do not, as the Centroid profiles'.
#[test]
fn the_header_names_the_build() {
    for name in Profile::builtin_names() {
        let p = Profile::builtin(name).unwrap().unwrap();
        let (text, _) = render(&[], &p, "t", "0.11.1+a1b2c3d.dirty").unwrap();
        let want = if p.comment_upper {
            "(CAMCRAFT 0.11.1 A1B2C3D.DIRTY)"
        } else {
            "(camcraft 0.11.1+a1b2c3d.dirty)"
        };
        assert_eq!(text.lines().nth(1), Some(want), "{name}:\n{text}");
        assert_eq!(
            build_line(&p, "t", "0.11.1+a1b2c3d.dirty"),
            Some((1, want.to_string())),
            "{name}"
        );
        // Without the commit, the version alone.
        let (text, _) = render(&[], &p, "t", "0.11.1").unwrap();
        assert_eq!(
            text.lines().nth(1).map(str::to_lowercase).as_deref(),
            Some("(camcraft 0.11.1)"),
            "{name}"
        );
        assert!(!text.to_lowercase().contains("verify"), "{name}:\n{text}");
    }
}

/// Where a profile puts the build, the line is found: first, after a block
/// numbered and a line left empty, or nowhere; a build cannot end its comment
/// early, nor a program named `{build}` be named the build.
#[test]
fn the_build_line_is_found_where_the_profile_puts_it() {
    let mut p = Profile::builtin("masso").unwrap().unwrap();
    p.footer = Vec::new();
    p.header = vec!["(made by {build})".into(), "G90".into()];
    assert_eq!(
        build_line(&p, "t", BUILD),
        Some((0, "(made by 1.2.3+0123abc)".into()))
    );
    p.header = vec![String::new(), "G90".into(), "({build})".into()];
    let (text, _) = render(&[], &p, "t", BUILD).unwrap();
    assert_eq!(text, "N10 G90\n(1.2.3+0123abc)\n");
    assert_eq!(
        build_line(&p, "t", BUILD),
        Some((1, "(1.2.3+0123abc)".into()))
    );
    p.header = vec!["({name})".into()];
    assert_eq!(build_line(&p, "t", BUILD), None);
    p.header = vec!["({name} {build})".into()];
    let (text, _) = render(&[], &p, "{build}", "9 (x)").unwrap();
    assert_eq!(text, "({build} 9 [x])\n");
}

/// A program camcraft wrote is known as its own by its head, for the name it
/// was written under, whichever build wrote it and in each built-in
/// profile's comment style; another name, a file without the line naming
/// camcraft, or one a person wrote with only the name, is not.
#[test]
fn a_program_is_known_as_camcrafts_by_its_head() {
    for name in Profile::builtin_names() {
        let p = Profile::builtin(name).unwrap().unwrap();
        let (text, _) = render(&[], &p, "top-02-T2", BUILD).unwrap();
        assert!(
            written_by_camcraft(&p, "top-02-T2", &text),
            "{name}: {text}"
        );
        let (older, _) = render(&[], &p, "top-02-T2", "0.9.0").unwrap();
        assert!(written_by_camcraft(&p, "top-02-T2", &older), "{name}");
        assert!(!written_by_camcraft(&p, "top-02-T3", &text), "{name}");
        let crlf = text.replace('\n', "\r\n");
        assert!(written_by_camcraft(&p, "top-02-T2", &crlf), "{name}");
    }
    let p = Profile::builtin("masso").unwrap().unwrap();
    assert!(!written_by_camcraft(&p, "top", "(top)\nG0 X0\n"));
    // Past the header's lines, not its head.
    let late = "G0 X0\nG1 X1\nG1 X2\n(top)\n(camcraft 0.19.1)\n";
    assert!(!written_by_camcraft(&p, "top", late));
    assert!(!written_by_camcraft(&p, "top", ""));
    assert!(written_by_camcraft(
        &p,
        "top",
        "(top)\n(camcraft 0.19.1)\nN10 G90\n"
    ));
}

/// Every built-in post lists the program's tools at its top, under its header
/// and before anything moves: each once, by number, whatever order they are
/// cut in, called what the change to it calls it, its comment kept inside its
/// comment; one with no name, by its number. Each reads back to its path.
#[test]
fn a_program_lists_its_tools() {
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(0.0, 0.0, 10.0)).unwrap();
    path.feed_to(dvec3(0.0, 0.0, 1.0), MoveRole::Plunge, 300.0)
        .unwrap();
    path.feed_to(dvec3(10.0, 0.0, 1.0), MoveRole::Cut, 1200.0)
        .unwrap();
    path.rapid_to(dvec3(10.0, 0.0, 10.0)).unwrap();
    for name in Profile::builtin_names() {
        let p = Profile::builtin(name).unwrap().unwrap();
        let spec = |tool: u32, comment: &str| ProgramSpec {
            tool,
            tool_comment: comment.into(),
            units: p.units,
            ..ProgramSpec::default()
        };
        // A control that changes no tool has one tool a program.
        let changes = p.changes_tools_in_program();
        let specs = if changes {
            vec![
                spec(12, "ball (long)"),
                spec(3, "downcut"),
                spec(12, "ball (long)"),
                spec(4, ""),
            ]
        } else {
            vec![spec(12, "ball (long)"), spec(12, "ball (long)")]
        };
        let parts: Vec<_> = specs.iter().map(|s| (&path, s)).collect();
        let (ops, from) = crate::op::lower_traced(&parts).unwrap();
        let (text, _, lines) = render_traced(&ops, &from, &p, "top", BUILD).unwrap();
        crate::readback::check_traced(&text, &parts, &p, &lines).unwrap();

        let all: Vec<&str> = text.lines().collect();
        let at = all.iter().position(|l| *l == p.comment("Tools")).unwrap();
        let want: &[&str] = if changes {
            &["T3 - downcut", "T4", "T12 - ball (long)"]
        } else {
            &["T12 - ball (long)"]
        };
        let want: Vec<String> = want.iter().map(|t| p.comment(t)).collect();
        assert_eq!(all[at + 1..=at + want.len()], want, "{name}:\n{text}");
        let after = all[at + 1 + want.len()];
        assert!(!want.iter().any(|t| t == after), "{name}: {after}");
        let said = text.matches(&p.comment("Tools")).count();
        assert_eq!(said, 1, "{name}: listed once");
        let first = all.iter().position(|l| l.contains("G0 ")).unwrap();
        assert!(at < first, "{name}:\n{text}");
    }
}
