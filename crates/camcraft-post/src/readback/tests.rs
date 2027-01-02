use super::*;
use camcraft_toolpath::path::toolpath::MoveRole;
use std::f64::consts::{FRAC_PI_2, PI};

fn moves(text: &str) -> Vec<Motion> {
    read(text)
        .unwrap()
        .into_iter()
        .filter_map(|s| match s.action {
            Action::Move(m) => Some(m),
            _ => None,
        })
        .collect()
}

fn at(x: f64, y: f64, z: f64) -> Position {
    [Some(x), Some(y), Some(z)]
}

fn near(a: DVec3, b: DVec3) -> bool {
    a.distance(b) < 1.0e-9
}

/// Lengths and feeds come out in millimetres, whatever units the program
/// was written in.
#[test]
fn inches_read_back_in_millimetres() {
    let m = moves("G21 G90\nG0 X1 Y2 Z3\nG20\nG1 X1 F10");
    assert_eq!(m[0].to, at(1.0, 2.0, 3.0));
    assert_eq!(m[1].to, at(25.4, 2.0, 3.0));
    assert_eq!(m[1].feed, Some(254.0));
}

/// Comments, line numbers and tape marks are not words, and what a comment
/// says is not done.
#[test]
fn comments_are_not_words() {
    let m = moves("%\nN10 G21 (G20 here) G90 ; G91\nN20 G0 X1 (Y5) Y2 Z0\n%");
    assert_eq!(
        m,
        [Motion {
            from: [None; 3],
            to: at(1.0, 2.0, 0.0),
            feed: None,
            arc: None,
        }]
    );
}

/// A move before the program says its units or its distance mode could go
/// anywhere, so it is refused, as is anything not understood.
#[test]
fn what_cannot_be_read_is_refused() {
    let refused = |text: &str, line: usize, what: &str| {
        let p = read(text).unwrap_err();
        assert_eq!(p.line, Some(line), "{p}");
        assert!(p.what.contains(what), "{p}");
    };
    refused("G90\nG0 X1", 2, "units");
    refused("G21\nG0 X1", 2, "distance mode");
    refused("G21 G90\nG41 X1", 2, "G41");
    refused("G21 G90\nG0 A10", 2, "A words");
    refused("G21 G90\nG0 X1 X2", 2, "twice");
    refused("G21 G90\nG0 G1 X1", 2, "two motions");
    refused("G21 G91\nG0 X1", 2, "not known");
    refused("G21 G90 (open", 1, "never closed");
    refused("G21 G90\nG0 X0 Y0 Z0\nG17 G2 X1 Y1 K1 F100", 3, "K is not");
    refused("G21 G90\nM6", 2, "no tool");
}

/// Centre offsets are from the start, and the direction is the word's: `G3`
/// counter-clockwise seen from the plane's normal, the short way or the long.
#[test]
fn an_arc_turns_the_way_its_word_says() {
    let start = "G21 G90 G17\nG0 X1 Y0 Z0\nG1 F100\n";
    let ccw = moves(&format!("{start}G3 X0 Y1 I-1 J0"));
    let t = ccw[1].arc.unwrap();
    assert!((t.sweep - FRAC_PI_2).abs() < 1e-12, "{t:?}");
    let mid = ccw[1].point_at(0.5).unwrap();
    assert!(near(mid, dvec3(0.5f64.sqrt(), 0.5f64.sqrt(), 0.0)), "{mid}");
    let cw = moves(&format!("{start}G2 X0 Y1 I-1 J0"));
    assert!((cw[1].arc.unwrap().sweep + 3.0 * FRAC_PI_2).abs() < 1e-12);
}

/// By radius, a positive one takes the short way round and a negative one the
/// long way.
#[test]
fn a_radius_says_which_way_round() {
    let start = "G21 G90 G17\nG0 X1 Y0 Z0\nG1 F100\n";
    let short = moves(&format!("{start}G3 X0 Y1 R1"))[1].arc.unwrap();
    assert!(near(short.centre, DVec3::ZERO), "{short:?}");
    assert!((short.sweep - FRAC_PI_2).abs() < 1e-12);
    let long = moves(&format!("{start}G3 X0 Y1 R-1"))[1].arc.unwrap();
    assert!(near(long.centre, dvec3(1.0, 1.0, 0.0)), "{long:?}");
    assert!((long.sweep - 3.0 * FRAC_PI_2).abs() < 1e-12);
    let p = read(&format!("{start}G3 X-3 Y0 R1")).unwrap_err();
    assert!(p.what.contains("too small"), "{p}");
}

/// Each plane takes its own two offsets and turns about its own normal; a
/// lead down in the XZ plane, as the golden fixture has one.
#[test]
fn an_upright_arc_turns_about_its_normal() {
    let m = moves("G21 G90\nG0 X12 Y11.5 Z-1\nG1 F100\nG18 G2 X13 Z-2 I1 K0");
    let t = m[1].arc.unwrap();
    assert_eq!(t.normal, DVec3::Y);
    assert!(near(t.centre, dvec3(13.0, 11.5, -1.0)), "{t:?}");
    assert!((t.sweep + FRAC_PI_2).abs() < 1e-12, "{t:?}");
    let p = read("G21 G90\nG0 X0 Y0 Z0\nG18 G2 X1 Z1 J1 F100").unwrap_err();
    assert!(p.what.contains("J is not a centre offset in G18"), "{p}");
}

/// Ends that coincide make a full turn, and a helix goes down as it turns.
#[test]
fn a_full_turn_of_helix() {
    let m = moves("G21 G90 G17\nG0 X1 Y0 Z0\nG3 X1 Y0 Z-1 I-1 J0 F100");
    let t = m[1].arc.unwrap();
    assert!((t.sweep - 2.0 * PI).abs() < 1e-12);
    assert!(near(m[1].point_at(0.5).unwrap(), dvec3(-1.0, 0.0, -0.5)));
}

/// Home and machine coordinates leave the axes they move unknown in work
/// coordinates; so do a tool change and a length offset.
#[test]
fn what_is_not_known_is_not_assumed() {
    let steps = read(concat!(
        "G21 G90\nG0 X1 Y2 Z3\nG28 G91 Z0\nG90\nG53 G0 X0\nG0 Y5\n",
        "T2 M6\nG0 X1 Y1\nG43 Z4 H2\nX2\nG49\nX3"
    ))
    .unwrap();
    let actions: Vec<&Action> = steps.iter().map(|s| &s.action).collect();
    assert!(actions.contains(&&Action::Home([false, false, true])));
    assert!(actions.contains(&&Action::Machine([Some(0.0), None, None])));
    assert!(actions.contains(&&Action::Change(2)));
    assert!(actions.contains(&&Action::LengthOffset(Some(2))));
    let m = moves(concat!(
        "G21 G90\nG0 X1 Y2 Z3\nG28 G91 Z0\nG90\nG53 G0 X0\nG0 Y5\n",
        "T2 M6\nG0 X1 Y1\nG43 Z4 H2\nX2\nG49\nX3"
    ));
    assert_eq!(m[1].from, [None, Some(2.0), None]);
    assert_eq!(m[2].from, [None; 3], "a tool change moves the machine");
    assert_eq!(m[3].from, [Some(1.0), Some(1.0), None]);
    assert_eq!(m[3].to, at(1.0, 1.0, 4.0));
    assert_eq!(m[5].from, [Some(2.0), Some(1.0), None]);
}

/// A peck drilling cycle, as the standard has it: across at the height it
/// starts at, down to R, pecks back to R between, and up to where it started
/// with G98, or to R with G99.
#[test]
fn a_peck_cycle_drills_as_the_standard_says() {
    let text = "G21 G90\nG0 X0 Y0 Z20\nG98\nG83 X10 Y5 Z-1.5 R7 Q2 F250\nG80";
    let m = moves(text);
    let feeds: Vec<f64> = m
        .iter()
        .filter(|m| m.feed.is_some())
        .map(|m| m.to[2].unwrap())
        .collect();
    assert_eq!(feeds, [5.0, 3.0, 1.0, -1.0, -1.5]);
    assert!(
        m.iter()
            .all(|m| m.feed.is_none_or(|f| (f - 250.0).abs() < 1e-9))
    );
    assert_eq!(m[1].to, at(10.0, 5.0, 20.0), "across at the start's height");
    assert_eq!(m.last().unwrap().to, at(10.0, 5.0, 20.0));
    // Never a rapid below what has been drilled.
    let mut floor = 7.0f64;
    for m in &m[2..] {
        let z = m.to[2].unwrap();
        if m.feed.is_some() {
            floor = floor.min(z);
        } else {
            assert!(z >= floor, "{m:?}");
        }
    }
    let r = moves(&text.replace("G98", "G99"));
    assert_eq!(r.last().unwrap().to, at(10.0, 5.0, 7.0));
}

/// A path of a rapid, a plunge, a cut and an arc, posted for Masso with each
/// line's source.
fn traced_program() -> (Toolpath, ProgramSpec, Profile, String, Vec<Option<Source>>) {
    let mut t = Toolpath::new();
    t.rapid_to(dvec3(0.0, 0.0, 10.0)).unwrap();
    t.feed_to(dvec3(0.0, 0.0, 0.0), MoveRole::Plunge, 300.0)
        .unwrap();
    t.feed_to(dvec3(10.0, 0.0, 0.0), MoveRole::Cut, 1200.0)
        .unwrap();
    let arc = camcraft_toolpath::path::toolpath::Arc {
        centre: dvec3(10.0, 5.0, 0.0),
        axis: DVec3::Z,
        sweep: PI,
    };
    t.arc_to(dvec3(10.0, 10.0, 0.0), arc, MoveRole::Cut, 1200.0)
        .unwrap();
    t.feed_to(dvec3(10.0, 10.0, 10.0), MoveRole::Retract, 900.0)
        .unwrap();
    let spec = ProgramSpec::default();
    let profile = Profile::builtin("masso").unwrap().unwrap();
    let (ops, from) = crate::op::lower_traced(&[(&t, &spec)]).unwrap();
    let (text, _, lines) =
        crate::render::render_traced(&ops, &from, &profile, "traced", "1.2.3").unwrap();
    (t, spec, profile, text, lines)
}

/// Each line's source, as the post records it, is what the line does read
/// back: the program as posted passes; a line said to do the move after its
/// own, a line that moves said to do nothing, and a line that does nothing
/// of the path said to do a move are each caught, on that line.
#[test]
fn a_lines_source_is_what_it_does() {
    let (path, spec, profile, text, from) = traced_program();
    let parts = [(&path, &spec)];
    check_traced(&text, &parts, &profile, &from).unwrap();

    let cut = from
        .iter()
        .position(|s| *s == Some(Source::of(0, 2)))
        .unwrap();
    let caught = |from: &[Option<Source>], line: usize| {
        let p = check_traced(&text, &parts, &profile, from).unwrap_err();
        assert_eq!(p.line, Some(line), "{p}");
        assert!(p.what.contains("the post says"), "{p}");
    };
    let mut wrong = from.clone();
    wrong[cut] = Some(Source::of(0, 3));
    caught(&wrong, cut + 1);
    let mut wrong = from.clone();
    wrong[cut] = None;
    caught(&wrong, cut + 1);
    let mut wrong = from.clone();
    wrong[0] = Some(Source::of(0, 0));
    caught(&wrong, 1);
    let mut wrong = from.clone();
    wrong.pop();
    assert!(check_traced(&text, &parts, &profile, &wrong).is_err());
}

/// An arc of any size and turn reads back to itself on every built-in post:
/// one so short that the one line it is written in ends near enough where it
/// started to be taken for no move is still done by that line. In inches,
/// where a word is out by up to 0.0013 mm, arcs 0.008 to 0.01 mm long were
/// refused, and with them a profile round a part with a rounded edge.
#[test]
fn an_arc_of_any_size_reads_back() {
    for name in Profile::builtin_names() {
        let profile = Profile::builtin(name).unwrap().unwrap();
        let mut refused = Vec::new();
        for k in 0..4000 {
            let k = f64::from(k);
            let part = |by: f64| (k * by).fract();
            // Radii from 0.002 to 20 mm and lengths from 0.001 mm to a whole
            // turn, level and as a helix, spread evenly, the same every run.
            let radius = 0.002 * 10f64.powf(4.0 * part(0.618_034));
            let most = radius * std::f64::consts::TAU;
            let length = 0.001 * (most / 0.001).powf(part(0.414_214));
            let sweep = length / radius * if part(0.5) > 0.25 { 1.0 } else { -1.0 };
            let centre = dvec3(90.0 * part(0.732_051), -70.0 * part(0.236_068), 0.0);
            let start = 7.0 * part(0.302_776);
            let fall = if part(0.25) > 0.6 { 0.1 * length } else { 0.0 };
            let at = |a: f64, z: f64| centre + dvec3(radius * a.cos(), radius * a.sin(), z);
            let (from, to) = (at(start, 0.0), at(start + sweep, -fall));
            let arc = camcraft_toolpath::path::toolpath::Arc {
                centre,
                axis: DVec3::Z,
                sweep,
            };
            let mut t = Toolpath::new();
            t.rapid_to(from + dvec3(5.0, 3.0, 10.0)).unwrap();
            t.feed_to(from + dvec3(5.0, 3.0, 0.0), MoveRole::Plunge, 300.0)
                .unwrap();
            t.feed_to(from, MoveRole::Cut, 1200.0).unwrap();
            t.arc_to(to, arc, MoveRole::Cut, 1200.0).unwrap();
            t.feed_to(to + dvec3(-4.0, 6.0, 0.0), MoveRole::Cut, 1200.0)
                .unwrap();
            t.feed_to(to + dvec3(-4.0, 6.0, 10.0), MoveRole::Retract, 900.0)
                .unwrap();
            let spec = ProgramSpec {
                units: profile.units,
                ..ProgramSpec::default()
            };
            let parts = [(&t, &spec)];
            let (ops, lines) = crate::op::lower_traced(&parts).unwrap();
            let (text, _, lines) =
                crate::render::render_traced(&ops, &lines, &profile, "arc", "1.2.3").unwrap();
            if let Err(p) = check_traced(&text, &parts, &profile, &lines) {
                refused.push(format!("radius {radius:.4} length {length:.4}: {p}"));
            }
        }
        assert!(
            refused.is_empty(),
            "{name}: {} refused, {}",
            refused.len(),
            refused
                .iter()
                .take(5)
                .cloned()
                .collect::<Vec<_>>()
                .join("; ")
        );
    }
}

/// The lines coming to a path's start may say its first move or nothing,
/// as a retract before it says nothing; the line that reaches it says its
/// first move.
#[test]
fn the_way_to_the_start_is_its_first_move() {
    let (path, spec, profile, text, from) = traced_program();
    let parts = [(&path, &spec)];
    let first: Vec<usize> = from
        .iter()
        .enumerate()
        .filter(|(_, s)| **s == Some(Source::of(0, 0)))
        .map(|(i, _)| i)
        .collect();
    // From nowhere known, down to its height and then across: two lines.
    assert_eq!(first.len(), 2, "{text}");
    let mut either = from.clone();
    either[first[0]] = None;
    check_traced(&text, &parts, &profile, &either).unwrap();
    let mut neither = from.clone();
    neither[first[1]] = None;
    let p = check_traced(&text, &parts, &profile, &neither).unwrap_err();
    assert_eq!(p.line, Some(first[1] + 1), "{p}");
}
