use camcraft_core::job::{Along, BoxOf, Origin, PointRef, Snap};
use camcraft_core::path::toolpath::{MoveRole, Toolpath};
use glam::dvec3;

use super::lines;
use crate::op::{Op, ProgramSpec, lower, lower_all};
use crate::profile::{Profile, ProgramUnits};
use crate::render::render;

fn box_point(of: BoxOf, x: Along, y: Along, z: Along, offset: [f64; 3]) -> Origin {
    Origin::BoxPoint {
        of,
        x,
        y,
        z,
        offset,
    }
}

fn picked(model: &str, snap: Snap) -> Origin {
    Origin::Point {
        point: PointRef {
            model: model.into(),
            snap,
            index: 0,
            at: [0.0; 3],
        },
        offset: [0.0; 3],
    }
}

/// Each kind of work zero says where it is, the place first.
#[test]
fn each_kind_of_work_zero_says_where_it_is() {
    use Along::{Center, Max, Min};
    let cases = [
        (
            box_point(BoxOf::Stock, Min, Min, Min, [0.0; 3]),
            "Work zero G54: stock, front left corner, bottom",
        ),
        (
            box_point(BoxOf::Stock, Max, Max, Max, [0.0; 3]),
            "Work zero G54: stock, back right corner, top",
        ),
        (
            box_point(BoxOf::Stock, Center, Min, Max, [0.0; 3]),
            "Work zero G54: stock, middle of the front edge, top",
        ),
        (
            box_point(BoxOf::Stock, Max, Center, Min, [0.0; 3]),
            "Work zero G54: stock, middle of the right edge, bottom",
        ),
        (
            box_point(BoxOf::Model, Center, Center, Center, [0.0; 3]),
            "Work zero G54: models' box, centre, halfway up",
        ),
        (
            Origin::ModelOrigin { offset: [0.0; 3] },
            "Work zero G54: the model's own zero",
        ),
        (
            picked("bracket", Snap::Vertex),
            "Work zero G54: a corner of model bracket",
        ),
        (
            picked("bracket", Snap::CircleCenter),
            "Work zero G54: the centre of a round edge of model bracket",
        ),
        (
            picked("bracket", Snap::EdgeMiddle),
            "Work zero G54: the middle of an edge of model bracket",
        ),
        (
            picked("jig (left) [2]", Snap::Vertex),
            "Work zero G54: a corner of model jig left 2",
        ),
    ];
    for (origin, want) in cases {
        assert_eq!(lines(54, &origin, false)[0], want, "{origin:?}");
    }
    let moved = Origin::ModelOrigin {
        offset: [1.5, 0.0, -2.0],
    };
    assert_eq!(
        lines(55, &moved, false),
        ["Work zero G55: the model's own zero, moved X1.5 Y0 Z-2 mm"]
    );
    assert_eq!(
        lines(55, &moved, true),
        ["Work zero G55: the model's own zero, moved X0.0591 Y0 Z-0.0787 in"]
    );
}

/// Where Z is zeroed on the stock's bottom or top, a second line says what to
/// touch it off on, and how far from it Z0 is where the zero is moved up or
/// down; anywhere else, nothing.
#[test]
fn the_touch_off_line_follows_where_z_is() {
    use Along::{Center, Max, Min};
    let touch = |of, z, dz: f64, inches| {
        lines(54, &box_point(of, Min, Min, z, [3.0, 0.0, dz]), inches)
            .get(1)
            .cloned()
    };
    assert_eq!(
        touch(BoxOf::Stock, Min, 0.0, false).as_deref(),
        Some("Touch off Z on the bed.")
    );
    assert_eq!(
        touch(BoxOf::Stock, Max, 0.0, false).as_deref(),
        Some("Touch off Z on the top of the stock.")
    );
    assert_eq!(
        touch(BoxOf::Stock, Min, 2.0, false).as_deref(),
        Some("Touch off Z on the bed and set Z0 2 mm above it.")
    );
    assert_eq!(
        touch(BoxOf::Stock, Max, -0.5, true).as_deref(),
        Some("Touch off Z on the top of the stock and set Z0 0.0197 in below it.")
    );
    assert_eq!(touch(BoxOf::Stock, Center, 0.0, false), None);
    assert_eq!(touch(BoxOf::Model, Min, 0.0, false), None);
    assert_eq!(touch(BoxOf::Model, Max, 0.0, false), None);
    assert_eq!(lines(54, &Origin::default(), false).len(), 1);
    assert_eq!(lines(54, &picked("m", Snap::Vertex), false).len(), 1);
}

/// A short path, cut at `G<wcs>` with its zero at `origin`.
fn spec(wcs: u8, origin: Origin, op_name: &str) -> (Toolpath, ProgramSpec) {
    let mut t = Toolpath::new();
    t.rapid_to(dvec3(0.0, 0.0, 10.0)).unwrap();
    t.feed_to(dvec3(0.0, 0.0, 0.0), MoveRole::Plunge, 300.0)
        .unwrap();
    t.feed_to(dvec3(10.0, 0.0, 0.0), MoveRole::Cut, 1000.0)
        .unwrap();
    (
        t,
        ProgramSpec {
            op_name: op_name.into(),
            wcs,
            work_zero: Some(origin),
            ..ProgramSpec::default()
        },
    )
}

/// In every built-in profile the lines are comments in its own form, after
/// the header and before the first operation's, each opened and closed once
/// whatever the model's name holds: a bracket in it is left out, a letter
/// outside ASCII written as the profile lets it.
#[test]
fn every_profile_writes_it_as_its_own_comments() {
    let bottom = box_point(BoxOf::Stock, Along::Min, Along::Min, Along::Min, [0.0; 3]);
    let named = picked("jig (left) é", Snap::Vertex);
    for name in Profile::builtin_names() {
        let p = Profile::builtin(name).unwrap().unwrap();
        let units = p.units;
        for origin in [&bottom, &named] {
            let (t, mut s) = spec(54, origin.clone(), "finish");
            s.units = units;
            let (text, _) = render(&lower(&t, &s).unwrap(), &p, "top", "0.0.0").unwrap();
            let all: Vec<&str> = text.lines().collect();
            let want: Vec<String> = lines(54, origin, units == ProgramUnits::Inch)
                .iter()
                .map(|l| p.comment(l))
                .collect();
            let at = all
                .iter()
                .position(|l| *l == want[0])
                .unwrap_or_else(|| panic!("{name}: no {} in\n{text}", want[0]));
            assert!(at >= p.header.len(), "{name}: inside the header\n{text}");
            for (k, w) in want.iter().enumerate() {
                assert_eq!(all[at + k], w, "{name}");
                let (open, close) = (&p.comment.0, &p.comment.1);
                assert!(w.starts_with(open.as_str()) && w.ends_with(close.as_str()));
                let inside = &w[open.len()..w.len() - close.len()];
                assert!(
                    !inside.contains(open.as_str()) && !inside.contains(close.as_str()),
                    "{name}: {w}"
                );
            }
            let section = all
                .iter()
                .position(|l| l.contains("FINISH - PARALLEL") || l.contains("finish - parallel"))
                .unwrap();
            assert!(at < section, "{name}: after the first operation\n{text}");
        }
        let line = p.comment(&lines(54, &named, false)[0]);
        if p.comment_upper {
            // Capitals, and only what its comments may hold.
            assert_eq!(
                line, "(WORK ZERO G54 A CORNER OF MODEL JIG LEFT )",
                "{name}"
            );
        } else {
            assert_eq!(
                line, "(Work zero G54: a corner of model jig left é)",
                "{name}"
            );
        }
        let bed = p.comment(&lines(54, &bottom, false)[1]);
        if p.comment_upper {
            assert_eq!(bed, "(TOUCH OFF Z ON THE BED.)", "{name}");
        } else {
            assert_eq!(bed, "(Touch off Z on the bed.)", "{name}");
        }
    }
}

/// A program of several operations says its work zero once, before the
/// first, and again before one cut at another offset or zero.
#[test]
fn several_zeros_in_one_program_are_each_said() {
    let bottom = box_point(BoxOf::Stock, Along::Min, Along::Min, Along::Min, [0.0; 3]);
    let top = box_point(BoxOf::Stock, Along::Min, Along::Min, Along::Max, [0.0; 3]);
    let parts = [
        spec(54, bottom.clone(), "a"),
        spec(54, bottom.clone(), "b"),
        spec(55, bottom.clone(), "c"),
        spec(55, top.clone(), "d"),
    ];
    let refs: Vec<_> = parts.iter().map(|(t, s)| (t, s)).collect();
    let ops = lower_all(&refs).unwrap();
    let said: Vec<(u8, &Origin)> = ops
        .iter()
        .filter_map(|o| match o {
            Op::WorkZero { wcs, origin } => Some((*wcs, origin)),
            _ => None,
        })
        .collect();
    assert_eq!(said, [(54, &bottom), (55, &bottom), (55, &top)]);
    // Each just before its operation.
    let names: Vec<String> = ops
        .windows(2)
        .filter_map(|w| match w {
            [Op::WorkZero { .. }, Op::SectionStart { op_name, .. }] => Some(op_name.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(names, ["a", "c", "d"]);
    // Asked of none, nothing is said.
    let (t, mut s) = spec(54, bottom, "a");
    s.work_zero = None;
    let ops = lower(&t, &s).unwrap();
    assert!(!ops.iter().any(|o| matches!(o, Op::WorkZero { .. })));
}
