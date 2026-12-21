use camcraft_core::job::{Along, BoxOf, Origin, PointRef, Snap};
use camcraft_core::path::toolpath::{MoveRole, Toolpath};
use glam::{DVec3, dvec3};

use super::{Corner, Earlier, Face, OnPins, StockAround, WorkZero, lines};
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

/// `origin`, with nothing said of the stock.
fn bare(origin: Origin) -> WorkZero {
    WorkZero {
        origin,
        stock: None,
        pins: None,
    }
}

/// `origin`, in one block from `min` to `max` measured from the zero.
fn in_block(origin: Origin, min: DVec3, max: DVec3) -> WorkZero {
    WorkZero {
        origin,
        stock: StockAround::of(&[(min, max)], 0.05),
        pins: None,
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
        assert_eq!(
            lines(54, &bare(origin.clone()), false),
            [want],
            "{origin:?}"
        );
    }
    let moved = bare(Origin::ModelOrigin {
        offset: [1.5, 0.0, -2.0],
    });
    assert_eq!(
        lines(55, &moved, false),
        ["Work zero G55: the model's own zero, moved X1.5 Y0 Z-2 mm"]
    );
    assert_eq!(
        lines(55, &moved, true),
        ["Work zero G55: the model's own zero, moved X0.0591 Y0 Z-0.0787 in"]
    );
}

/// A zero no box names says how far it is from the stock's front left
/// corner; one on the stock's box does not, its place saying it.
#[test]
fn a_zero_no_box_names_is_measured_from_the_stocks_corner() {
    let (min, max) = (dvec3(-12.5, -8.0, -20.0), dvec3(87.5, 52.0, 0.0));
    let own = in_block(Origin::ModelOrigin { offset: [0.0; 3] }, min, max);
    assert_eq!(
        lines(54, &own, false)[0],
        "Work zero G54: the model's own zero, X12.5 Y8 mm from the stock's front left corner"
    );
    let corner = in_block(picked("plate", Snap::Vertex), min, max);
    assert_eq!(
        lines(54, &corner, true)[0],
        "Work zero G54: a corner of model plate, X0.4921 Y0.315 in from the stock's front \
         left corner"
    );
    let on_box = in_block(
        box_point(BoxOf::Stock, Along::Min, Along::Min, Along::Max, [0.0; 3]),
        dvec3(0.0, 0.0, -20.0),
        dvec3(100.0, 60.0, 0.0),
    );
    assert_eq!(
        lines(54, &on_box, false)[0],
        "Work zero G54: stock, front left corner, top"
    );
}

/// Where the stock is known, a second line says where Z0 is against the bed
/// and the stock's top, and on either, to touch Z off there; within the
/// tolerance the job posts at of a face is on it.
#[test]
fn the_second_line_says_where_z0_is() {
    let z = |bottom: f64, top: f64, inches: bool| {
        let zero = in_block(
            Origin::default(),
            dvec3(0.0, 0.0, bottom),
            dvec3(100.0, 60.0, top),
        );
        lines(54, &zero, inches)[1].clone()
    };
    assert_eq!(
        z(0.0, 20.0, false),
        "Z0 is on the bed, under the stock. Touch off Z on the bed."
    );
    assert_eq!(
        z(-0.03, 19.97, false),
        "Z0 is on the bed, under the stock. Touch off Z on the bed."
    );
    assert_eq!(
        z(-20.0, 0.0, false),
        "Z0 is the top of the stock, 20 mm above the bed. Touch off Z on the top of the stock."
    );
    assert_eq!(
        z(-20.0, 0.0, true),
        "Z0 is the top of the stock, 0.7874 in above the bed. Touch off Z on the top of the \
         stock."
    );
    assert_eq!(
        z(-16.8, 3.2, false),
        "Z0 is 16.8 mm above the bed and 3.2 mm below the top of the stock."
    );
    assert_eq!(
        z(-22.0, -2.0, false),
        "Z0 is 2 mm above the top of the stock and 22 mm above the bed."
    );
    assert_eq!(
        z(2.0, 22.0, false),
        "Z0 is 2 mm below the bed and 22 mm below the top of the stock."
    );
    // Without the stock, nothing of it.
    assert_eq!(lines(54, &bare(Origin::default()), false).len(), 1);
}

/// Blocks of other heights: the highest top and the lowest bottom, named so.
#[test]
fn blocks_of_other_heights_are_named_by_the_highest_and_the_lowest() {
    let zero = |blocks: &[(DVec3, DVec3)]| {
        let zero = WorkZero {
            origin: Origin::default(),
            stock: StockAround::of(blocks, 0.05),
            pins: None,
        };
        lines(54, &zero, false)[1].clone()
    };
    let tall = (dvec3(0.0, 0.0, -20.0), dvec3(50.0, 50.0, 0.0));
    let short = (dvec3(60.0, 0.0, -20.0), dvec3(110.0, 50.0, -5.0));
    assert_eq!(
        zero(&[tall, short]),
        "Z0 is the top of the highest stock, 20 mm above the bed. Touch off Z on the top of \
         the highest stock."
    );
    let raised = (dvec3(60.0, 0.0, -15.0), dvec3(110.0, 50.0, 0.0));
    assert_eq!(
        zero(&[tall, raised]),
        "Z0 is the top of the stock, 20 mm above the bottom of the lowest stock. Touch off Z \
         on the top of the stock."
    );
    let on_bed = (dvec3(0.0, 0.0, 0.0), dvec3(50.0, 50.0, 20.0));
    let on_riser = (dvec3(60.0, 0.0, 5.0), dvec3(110.0, 50.0, 25.0));
    assert_eq!(
        zero(&[on_bed, on_riser]),
        "Z0 is on the bottom of the lowest stock. Touch off Z on the bottom of the lowest stock."
    );
}

/// A short path, cut at `G<wcs>` with its zero `zero`.
fn spec(wcs: u8, zero: WorkZero, op_name: &str) -> (Toolpath, ProgramSpec) {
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
            work_zero: Some(zero),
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
    let (min, max) = (dvec3(0.0, 0.0, 0.0), dvec3(100.0, 60.0, 20.0));
    let bottom = in_block(
        box_point(BoxOf::Stock, Along::Min, Along::Min, Along::Min, [0.0; 3]),
        min,
        max,
    );
    let named = in_block(picked("jig (left) é", Snap::Vertex), min, max);
    for name in Profile::builtin_names() {
        let p = Profile::builtin(name).unwrap().unwrap();
        let units = p.units;
        for zero in [&bottom, &named] {
            let (t, mut s) = spec(54, zero.clone(), "finish");
            s.units = units;
            let (text, _) = render(&lower(&t, &s).unwrap(), &p, "top", "0.0.0").unwrap();
            let all: Vec<&str> = text.lines().collect();
            let want: Vec<String> = lines(54, zero, units == ProgramUnits::Inch)
                .iter()
                .map(|l| p.comment(l))
                .collect();
            assert_eq!(want.len(), 2, "{name}");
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
        let bed = p.comment(&lines(54, &bottom, false)[1]);
        if p.comment_upper {
            // Capitals, and only what its comments may hold.
            assert_eq!(
                line,
                "(WORK ZERO G54 A CORNER OF MODEL JIG LEFT , X0 Y0 MM FROM THE STOCKS FRONT LEFT \
                 CORNER)",
                "{name}"
            );
            assert_eq!(
                bed, "(Z0 IS ON THE BED, UNDER THE STOCK. TOUCH OFF Z ON THE BED.)",
                "{name}"
            );
        } else {
            assert_eq!(
                line,
                "(Work zero G54: a corner of model jig left é, X0 Y0 mm from the stock's front \
                 left corner)",
                "{name}"
            );
            assert_eq!(
                bed, "(Z0 is on the bed, under the stock. Touch off Z on the bed.)",
                "{name}"
            );
        }
    }
}

/// A program of several operations says its work zero once, before the
/// first, and again before one cut at another offset or zero.
#[test]
fn several_zeros_in_one_program_are_each_said() {
    let bottom = bare(box_point(
        BoxOf::Stock,
        Along::Min,
        Along::Min,
        Along::Min,
        [0.0; 3],
    ));
    let top = bare(box_point(
        BoxOf::Stock,
        Along::Min,
        Along::Min,
        Along::Max,
        [0.0; 3],
    ));
    let parts = [
        spec(54, bottom.clone(), "a"),
        spec(54, bottom.clone(), "b"),
        spec(55, bottom.clone(), "c"),
        spec(55, top.clone(), "d"),
    ];
    let refs: Vec<_> = parts.iter().map(|(t, s)| (t, s)).collect();
    let ops = lower_all(&refs).unwrap();
    let said: Vec<(u8, &WorkZero)> = ops
        .iter()
        .filter_map(|o| match o {
            Op::WorkZero { wcs, zero } => Some((*wcs, zero)),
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

/// A program that starts after others of its setup cut the top its zero is
/// on says where Z0 is against the stock as it now stands, and how to set
/// it: on what is left of the top or on the bed, where all of it is gone;
/// on a corner still uncut, where only some of it is (decision 0108).
#[test]
fn a_zero_on_a_top_cut_away_says_how_to_set_it() {
    let zero = |top: f64, face: Face, inches: bool| {
        let stock = StockAround::of(&[(dvec3(0.0, 0.0, -22.0), dvec3(100.0, 60.0, top))], 0.05)
            .unwrap()
            .after(Earlier { top: 0.0, face });
        let zero = WorkZero {
            origin: Origin::default(),
            stock: Some(stock),
            pins: None,
        };
        lines(54, &zero, inches)[1].clone()
    };
    assert_eq!(
        zero(-2.0, Face::Gone, false),
        "Z0 is 2 mm above the top of the stock as it now stands, and 22 mm above the bed. \
         Earlier programs cut away the top that Z0 was on. Touch off Z on the top of the stock \
         and set Z to -2, or touch off on the bed and set Z to -22."
    );
    assert_eq!(
        zero(-2.0, Face::Gone, true),
        "Z0 is 0.0787 in above the top of the stock as it now stands, and 0.8661 in above the \
         bed. Earlier programs cut away the top that Z0 was on. Touch off Z on the top of the \
         stock and set Z to -0.0787, or touch off on the bed and set Z to -0.8661."
    );
    assert_eq!(
        zero(0.0, Face::Part(Some(Corner::BackRight)), false),
        "Z0 is the top of the stock, 22 mm above the bed. Earlier programs cut away part of \
         it. Touch off Z on the top of the stock at its back right corner, which is still \
         uncut."
    );
    assert_eq!(
        zero(0.0, Face::Part(None), false),
        "Z0 is the top of the stock, 22 mm above the bed. Earlier programs cut away part of \
         it. Touch off Z only where the top of the stock is still uncut."
    );
    // All of it still there: as the setup's first program says it.
    assert_eq!(
        zero(0.0, Face::Whole, false),
        "Z0 is the top of the stock, 22 mm above the bed. Touch off Z on the top of the stock."
    );
}

/// A zero on the bed, or between, is where it was whatever was cut above
/// it: only the top it is measured against is the stock as it now stands.
#[test]
fn a_zero_off_the_top_is_measured_against_the_top_as_it_now_stands() {
    let zero = |origin_top: f64| {
        let stock = StockAround::of(&[(dvec3(0.0, 0.0, 0.0), dvec3(100.0, 60.0, 18.0))], 0.05)
            .unwrap()
            .after(Earlier {
                top: origin_top,
                face: Face::Gone,
            });
        let zero = WorkZero {
            origin: Origin::default(),
            stock: Some(stock),
            pins: None,
        };
        lines(54, &zero, false)[1].clone()
    };
    assert_eq!(
        zero(20.0),
        "Z0 is on the bed, under the stock. Touch off Z on the bed."
    );
    let between = StockAround::of(&[(dvec3(0.0, 0.0, -10.0), dvec3(100.0, 60.0, 8.0))], 0.05)
        .unwrap()
        .after(Earlier {
            top: 10.0,
            face: Face::Gone,
        });
    assert_eq!(
        lines(
            54,
            &WorkZero {
                origin: Origin::default(),
                stock: Some(between),
                pins: None,
            },
            false
        )[1],
        "Z0 is 10 mm above the bed and 8 mm below the top of the stock as it now stands."
    );
}

/// A setup set on dowel pins says to set the block on them, to keep X and
/// Y as the setup that bored the holes zeroed them, copied where it was on
/// another offset, and to touch off only Z; never to find X or Y on the
/// block. The setup that bores them says to leave the spoilboard in place
/// (decision 0125).
#[test]
fn a_setup_on_pins_says_to_touch_off_only_z() {
    use Along::{Max, Min};
    let on = |offset| WorkZero {
        pins: Some(OnPins::On {
            from: "top".into(),
            offset,
        }),
        ..in_block(
            box_point(BoxOf::Stock, Min, Min, Max, [0.0; 3]),
            dvec3(0.0, 0.0, -20.0),
            dvec3(100.0, 60.0, 0.0),
        )
    };
    assert_eq!(
        lines(55, &on(Some(54)), false),
        [
            "Work zero G55: X and Y as setup top left them, the block on the two pins",
            "Set the block on the two pins. Do not touch off X or Y.",
            "Copy X and Y from G54 to G55.",
            "Z0 is the top of the stock, 20 mm above the bed. Touch off Z on the top of the stock.",
        ]
    );
    // On the same offset, or one not known: nothing to copy.
    for offset in [Some(55), None] {
        let said = lines(55, &on(offset), false);
        assert_eq!(said.len(), 3, "{said:?}");
        assert!(!said.iter().any(|l| l.contains("Copy")), "{said:?}");
    }
    // Without the stock, where Z is touched off, from the origin.
    let bare = WorkZero {
        stock: None,
        ..on(None)
    };
    assert_eq!(
        lines(55, &bare, false)[2],
        "Touch off only Z, on the top of the stock."
    );
    // Nothing says where X or Y is on the block.
    for line in lines(55, &on(Some(54)), false) {
        assert!(!line.contains("corner"), "{line}");
    }

    let bores = WorkZero {
        pins: Some(OnPins::Bores {
            located: "bottom".into(),
        }),
        ..in_block(
            box_point(BoxOf::Stock, Min, Min, Max, [0.0; 3]),
            dvec3(0.0, 0.0, -20.0),
            dvec3(100.0, 60.0, 0.0),
        )
    };
    let said = lines(54, &bores, false);
    assert_eq!(said[0], "Work zero G54: stock, front left corner, top");
    assert_eq!(
        said[2],
        "The pin holes go into the spoilboard. Leave the spoilboard in place until setup bottom \
         is cut."
    );
}
