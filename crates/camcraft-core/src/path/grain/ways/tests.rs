//! Turning the stretches a finish cuts conventional against the grain, on
//! passes laid by hand and read as the samples say.

use glam::{DVec3, dvec3};

use super::*;
use crate::load::{Band, GrainReading, Meeting, Samples, Travel};
use crate::path::toolpath::{Facts, Hand, Lay, MoveRole, PassRef, Toolpath};

const FEED: f64 = 1000.0;

fn params() -> WaysParams {
    WaysParams {
        margin: 1.0,
        stay_down: 5.0,
        tolerance: 1.0e-3,
    }
}

/// A sample as `c` says, as cut and backwards: `c` conventional against the
/// grain as cut, climbing backwards; `b` the other way round; `x`
/// conventional both ways; `.` neither.
fn sample(c: char) -> (Option<Meeting>, Option<Meeting>) {
    let m = |band, travel| Some(Meeting::new(band, travel, 1.0));
    match c {
        'c' => (
            m(Band::Against, Travel::Conventional),
            m(Band::Against, Travel::Climbing),
        ),
        'b' => (
            m(Band::Against, Travel::Climbing),
            m(Band::Against, Travel::Conventional),
        ),
        'x' => (
            m(Band::Against, Travel::Conventional),
            m(Band::Against, Travel::Conventional),
        ),
        _ => (
            m(Band::Neutral, Travel::Across),
            m(Band::Neutral, Travel::Across),
        ),
    }
}

/// `path` read as `each` says, a string of samples for each of its moves in
/// order, a link's empty: as cut, and backwards.
fn read(path: &Toolpath, each: &[&str]) -> (GrainReading, GrainReading) {
    assert_eq!(each.len(), path.len());
    let (ahead, back): (Samples, Samples) =
        each.iter().map(|s| s.chars().map(sample).unzip()).unzip();
    (
        GrainReading::of_samples(path, ahead),
        GrainReading::of_samples(path, back),
    )
}

/// `n` of `c`.
fn run(c: char, n: usize) -> String {
    std::iter::repeat_n(c, n).collect()
}

/// A path of three passes back and forth along X, 1 mm apart, each 40 mm
/// long, told they lie over the part with the material on their right.
fn zigzag() -> Toolpath {
    let facts = Facts {
        lay: Some(Lay::OverPart),
        hand: Some(Hand::Right),
        ..Facts::none()
    };
    let mut t = Toolpath::new();
    for (k, y) in [0.0, 1.0, 2.0].into_iter().enumerate() {
        let (a, b) = if k % 2 == 0 { (0.0, 40.0) } else { (40.0, 0.0) };
        t.link_to(dvec3(a, y, 0.0), FEED, facts).unwrap();
        t.feed_to(dvec3(b, y, 0.0), MoveRole::Cut, FEED).unwrap();
    }
    t
}

/// Where each pass of `path` cuts, from and to, seen along X: from where its
/// first cut starts to where its last ends.
fn cuts(path: &Toolpath) -> Vec<(usize, f64, f64)> {
    let mut out = Vec::new();
    for (k, pass) in path.pass_list().enumerate() {
        let mut at = pass.join_moves.last().map_or(DVec3::ZERO, |m| m.to);
        let mut span: Option<(f64, f64)> = None;
        for m in pass.body {
            if m.role == MoveRole::Cut {
                span = Some((span.map_or(at.x, |s| s.0), m.to.x));
            }
            at = m.to;
        }
        if let Some((a, b)) = span {
            out.push((k, a, b));
        }
    }
    out
}

/// How long `path`'s cuts are.
fn cut_length(path: &Toolpath) -> f64 {
    path.steps()
        .filter(|(_, m)| m.role == MoveRole::Cut)
        .filter_map(|(from, m)| from.map(|f| m.length(f)))
        .sum()
}

/// Nothing cut conventional against the grain, nothing turned: the path is
/// the one it was, pass for pass.
#[test]
fn a_path_with_nothing_against_is_as_it_was() {
    let path = zigzag();
    let dots = run('.', 40);
    let (ahead, back) = read(&path, &["", &dots, "", &dots, "", &dots]);
    let (out, report) = ways(&path, (&ahead, &back), &params()).unwrap();
    assert_eq!(out, path);
    assert_eq!(report, Ways::default());
}

/// A stretch in the middle of a pass cut conventional against the grain is
/// cut on its own, backwards, from a tool's radius past each end into the
/// ground either way: the pass up to it, a hop over the stock to its far
/// end, back over it, a hop back and on. Turning the whole pass would lift
/// twice too, and go further. Each link added is told to hop; nothing else
/// moves.
#[test]
fn a_stretch_in_the_middle_is_cut_backwards() {
    let path = zigzag();
    let dots = run('.', 40);
    let middle = format!("{}{}{}", run('.', 10), run('c', 10), run('.', 20));
    let (ahead, back) = read(&path, &["", &dots, "", &middle, "", &dots]);
    let (out, report) = ways(&path, (&ahead, &back), &params()).unwrap();
    out.check().unwrap();
    // The second pass runs from x = 40 to 0: its stretch from 30 to 20.
    let got = cuts(&out);
    let want = [
        (0, 0.0, 40.0),
        (1, 40.0, 31.0),
        (2, 19.0, 31.0),
        (3, 19.0, 0.0),
        (4, 0.0, 40.0),
    ];
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (g, w) in got.iter().zip(want) {
        assert_eq!(g.0, w.0, "{got:?}");
        assert!(
            (g.1 - w.1).abs() < 1e-9 && (g.2 - w.2).abs() < 1e-9,
            "{got:?}"
        );
    }
    assert!((cut_length(&out) - cut_length(&path)).abs() < 1e-9);
    let told: Vec<Facts> = out.pass_list().map(|p| p.facts).collect();
    assert_eq!(told[1].hop_onto, None);
    assert_eq!(told[2].hop_onto, Some(true));
    assert_eq!(told[3].hop_onto, Some(true));
    assert_eq!(told[4].hop_onto, None, "the pass after ends where it did");
    // Cut backwards, its material is on its other side.
    assert_eq!(told[2].hand, Some(Hand::Left));
    assert_eq!(told[3].hand, Some(Hand::Right));
    assert!(told[1..=3].iter().all(|f| f.closed == Some(false)));
    assert_eq!(report.stretches, 1);
    assert_eq!(report.links, 2);
    assert!((report.length - 12.0).abs() < 1e-9, "{report:?}");
    assert!((report.conventional - 10.0).abs() < 1e-9, "{report:?}");
    assert!(report.left.abs() < 1e-9, "{report:?}");
}

/// A stretch at a pass's end takes one hop: the pass is cut up to it and
/// it is cut back from the end, so the pass ends where the stretch began,
/// and the way onto the next pass, which now starts further off, hops too.
#[test]
fn a_stretch_at_the_end_takes_one_lift() {
    let path = zigzag();
    let dots = run('.', 40);
    let end = format!("{}{}", run('.', 30), run('c', 10));
    let (ahead, back) = read(&path, &["", &dots, "", &end, "", &dots]);
    let (out, report) = ways(&path, (&ahead, &back), &params()).unwrap();
    out.check().unwrap();
    let got = cuts(&out);
    assert_eq!(got.len(), 4, "{got:?}");
    assert!((got[1].1 - 40.0).abs() < 1e-9 && (got[1].2 - 11.0).abs() < 1e-9);
    assert!((got[2].1 - 0.0).abs() < 1e-9 && (got[2].2 - 11.0).abs() < 1e-9);
    let told: Vec<Facts> = out.pass_list().map(|p| p.facts).collect();
    assert_eq!(told[2].hop_onto, Some(true));
    assert_eq!(told[3].hop_onto, Some(true));
    assert_eq!(report.links, 1);
    assert!(report.left.abs() < 1e-9, "{report:?}");
}

/// A pass most of whose length against the grain is conventional, with
/// nothing against the grain climbing, is turned whole where that lifts no
/// more than cutting its stretches backwards: a pass alone, nothing before
/// or after it to come from or go to.
#[test]
fn a_pass_alone_is_turned_whole() {
    let mut path = Toolpath::new();
    path.link_to(DVec3::ZERO, FEED, Facts::none()).unwrap();
    path.feed_to(dvec3(40.0, 0.0, 0.0), MoveRole::Cut, FEED)
        .unwrap();
    let pattern = format!("{}{}{}", run('c', 10), run('.', 10), run('c', 20));
    let (ahead, back) = read(&path, &["", &pattern]);
    let (out, report) = ways(&path, (&ahead, &back), &params()).unwrap();
    assert_eq!(cuts(&out), [(0, 40.0, 0.0)]);
    assert_eq!(report.passes, 1);
    assert_eq!(report.links, 0);
    assert_eq!(out.pass_list().next().unwrap().facts.hop_onto, Some(true));
}

/// A closed ring is turned the way that puts more of its length against the
/// grain climbing, from where it started, so nothing about it moves; what is
/// then conventional, which climbed as laid, is cut backwards on its own.
#[test]
fn a_ring_is_turned_the_way_more_of_it_climbs() {
    let facts = Facts {
        closed: Some(true),
        lay: Some(Lay::AtLevel(0.0)),
        hand: Some(Hand::Right),
        ..Facts::none()
    };
    let corners = [
        dvec3(10.0, 0.0, 0.0),
        dvec3(10.0, 10.0, 0.0),
        dvec3(0.0, 10.0, 0.0),
        DVec3::ZERO,
    ];
    let mut path = Toolpath::new();
    path.link_to(DVec3::ZERO, FEED, facts).unwrap();
    for c in corners {
        path.feed_to(c, MoveRole::Cut, FEED).unwrap();
    }
    let c = run('c', 10);
    let (ahead, back) = read(&path, &["", &c, &c, &c, &c]);
    let (out, report) = ways(&path, (&ahead, &back), &params()).unwrap();
    out.check().unwrap();
    assert_eq!(report.rings, 1);
    assert_eq!(report.stretches, 0);
    let pass = out.pass_list().next().unwrap();
    assert_eq!(pass.facts.closed, Some(true));
    assert_eq!(pass.facts.hand, Some(Hand::Left));
    assert_eq!(pass.facts.hop_onto, None, "it starts where it did");
    let ends: Vec<DVec3> = pass.body.iter().map(|m| m.to).collect();
    assert_eq!(
        ends,
        [
            dvec3(0.0, 10.0, 0.0),
            dvec3(10.0, 10.0, 0.0),
            dvec3(10.0, 0.0, 0.0),
            DVec3::ZERO
        ]
    );
    // One side climbing as laid: turned, it is cut backwards on its own.
    let b = run('b', 10);
    let (ahead, back) = read(&path, &["", &c, &b, &c, &c]);
    let (out, report) = ways(&path, (&ahead, &back), &params()).unwrap();
    out.check().unwrap();
    assert_eq!(report.rings, 1);
    assert_eq!(report.stretches, 1);
    assert!(report.left.abs() < 1e-9, "{report:?}");
}

/// What cannot be turned is left as it is and counted: a pass laid down a
/// wall, as a ramp's; a move that is no cut, as a strategy's own ramp onto
/// a ring; a sample conventional both ways.
#[test]
fn what_cannot_be_turned_is_left() {
    let mut path = zigzag();
    let down = Facts {
        lay: Some(Lay::Other),
        ..Facts::none()
    };
    let mut other = Toolpath::new();
    for (k, pass) in path.pass_list().enumerate() {
        let facts = if k == 1 { down } else { pass.facts };
        other.append_pass(PassRef { facts, ..pass }).unwrap();
    }
    path = other;
    let dots = run('.', 40);
    let c = run('c', 40);
    let (ahead, back) = read(&path, &["", &dots, "", &c, "", &dots]);
    let (out, report) = ways(&path, (&ahead, &back), &params()).unwrap();
    assert_eq!(out, path);
    assert!((report.left - 40.0).abs() < 1e-9, "{report:?}");

    let mut ramp = Toolpath::new();
    ramp.link_to(dvec3(0.0, 0.0, 1.0), FEED, Facts::none())
        .unwrap();
    ramp.feed_to(DVec3::ZERO.with_x(10.0), MoveRole::Transition, FEED)
        .unwrap();
    ramp.feed_to(dvec3(20.0, 0.0, 0.0), MoveRole::Cut, FEED)
        .unwrap();
    let (ahead, back) = read(&ramp, &["", &run('c', 10), &run('c', 10)]);
    let (out, report) = ways(&ramp, (&ahead, &back), &params()).unwrap();
    out.check().unwrap();
    // The ramp as laid; the cut after it backwards, on its own.
    let first = out.pass_list().next().unwrap();
    assert_eq!(first.body[0].role, MoveRole::Transition);
    assert!((first.body[0].to.x - 10.0).abs() < 1e-9);
    assert_eq!(report.stretches, 1);
    let ramp_length = dvec3(10.0, 0.0, -1.0).length();
    assert!((report.left - ramp_length).abs() < 1e-9, "{report:?}");

    let x = run('x', 40);
    let path = zigzag();
    let (ahead, back) = read(&path, &["", &dots, "", &x, "", &dots]);
    let (out, report) = ways(&path, (&ahead, &back), &params()).unwrap();
    assert_eq!(out, path);
    assert!((report.left - 40.0).abs() < 1e-9, "{report:?}");
}
