//! Presets worked out by hand, against the first mill's own chart, and
//! chosen by material ([decision 0083], stage 4).
//!
//! [decision 0083]: ../../../../docs/decisions/0083-metals.md

use super::*;
use camcraft_job::{Grade, Job, MaterialKind, Operation, StrategySpec};

use crate::spindle_presets;

const INCH: f64 = 25.4;

fn close(a: f64, b: f64, by: f64) -> bool {
    (a - b).abs() <= by
}

fn steel() -> Material {
    Material::of(MaterialKind::Steel)
}

fn aluminium() -> Material {
    Material::of(MaterialKind::Aluminium)
}

/// A carbide end mill `d` across with `flutes`, saying nothing else: its
/// flutes taken as two diameters, its stick-out three.
fn end_mill(d: f64, flutes: u32) -> ToolSpec {
    ToolSpec {
        diameter: d,
        flutes: Some(flutes),
        material: Some(ToolMaterial::Carbide),
        ..ToolSpec::default()
    }
}

/// The spindle preset called `name`, on a machine.
fn preset(name: &str) -> Machine {
    let mut presets = spindle_presets().into_iter();
    presets.find(|p| p.name == name).unwrap().machine
}

/// The first mill, with the fastest feed its maker gives: 100 in/min.
fn mr1() -> Machine {
    Machine {
        fastest_feed: Some(2540.0),
        ..preset("Langmuir MR-1")
    }
}

/// One row of the first mill's maker's chart for roughing with coated
/// carbide (decision 0083, "Small machines and the first one"): the tool,
/// its speed, the widest and deepest cut, and its feeds, least and most.
struct Chart {
    d: f64,
    rpm: u32,
    width: f64,
    depth: f64,
    feed: (f64, f64),
}

/// The chart's mild steel, four flutes, climbing.
const CHART_STEEL: [Chart; 4] = [
    Chart {
        d: INCH / 8.0,
        rpm: 8000,
        width: 0.51,
        depth: 1.9,
        feed: (380.0, 760.0),
    },
    Chart {
        d: INCH / 4.0,
        rpm: 8000,
        width: 0.76,
        depth: 3.8,
        feed: (510.0, 1270.0),
    },
    Chart {
        d: INCH * 3.0 / 8.0,
        rpm: 7200,
        width: 1.27,
        depth: 5.1,
        feed: (760.0, 1780.0),
    },
    Chart {
        d: INCH / 2.0,
        rpm: 5300,
        width: 1.27,
        depth: 6.35,
        feed: (635.0, 1270.0),
    },
];

/// The chart's aluminium, two flutes.
const CHART_ALUMINIUM: [Chart; 4] = [
    Chart {
        d: INCH / 8.0,
        rpm: 8000,
        width: 0.76,
        depth: 3.2,
        feed: (380.0, 760.0),
    },
    Chart {
        d: INCH / 4.0,
        rpm: 8000,
        width: 1.27,
        depth: 6.35,
        feed: (760.0, 1270.0),
    },
    Chart {
        d: INCH * 3.0 / 8.0,
        rpm: 8000,
        width: 1.27,
        depth: 9.5,
        feed: (1520.0, 2540.0),
    },
    Chart {
        d: INCH / 2.0,
        rpm: 8000,
        width: 1.27,
        depth: 12.7,
        feed: (1520.0, 2540.0),
    },
];

/// What set a milling cutter's full-width depth, worked out: none for a
/// chamfer mill.
fn depth_by(w: &WorkedOut) -> Option<DepthBy> {
    w.mill().unwrap().depth.map(|d| d.by)
}

/// What a preset worked out says, as numbers: speed, feed, width, depth,
/// ramp feed, plunge feed.
fn figures(w: &WorkedOut) -> (u32, f64, f64, f64, f64, f64) {
    let p = &w.preset;
    (
        p.rpm.unwrap(),
        p.feed.unwrap(),
        p.stepover.unwrap(),
        p.stepdown.unwrap(),
        p.ramp_feed.unwrap(),
        p.plunge_feed.unwrap(),
    )
}

/// On the MR-1, the presets worked out for 1/8, 1/4, 3/8 and 1/2 in
/// four-flute carbide end mills in mild steel, by hand:
///
/// - speed 30 m/min, the least the sources give carbide in mild steel:
///   `30 000 / (π d)`, 3 007, 1 503, 1 002 and 751 rev/min;
/// - chip the least the sources give at each, no thinner than 0.007: 0.007
///   (the builder's 0.005 at 3 mm is under it), 0.017, 0.0353 and 0.0515 mm;
///   a tenth of the tool wide a tooth takes 0.6 of its chip load, so its
///   chip load is the chip over 0.6, and the feed that times 4 flutes and
///   the speed, rounded down: 140, 170, 235 and 257 mm/min;
/// - a full-width cut one diameter deep, at that feed: its mean chip `2 fz
///   / π`, kc `1600 h^−0.23`, its torque a millimetre deep `D · fz · z · kc
///   / (2000 π)`, 0.116, 0.461, 1.212 and 2.161 N·m; the MR-1 has 4.75 N·m
///   below 5 030 rev/min, half of it 2.37: 20.4, 5.15, 1.96 and 1.10 mm. Its
///   bend a millimetre deep, the force `2 M / D` at the tip of a tool three
///   diameters out with flutes two diameters long, 0.0137, 0.0135, 0.0158
///   and 0.0159 mm, so 0.025 mm at 1.83, 1.85, 1.58 and 1.58 mm. The
///   lesser, rounded down: 1.82, 1.84, 1.58 (each the bend) and 1.09 mm (the
///   torque).
///
/// Against the chart, every figure is as cautious or more: the speed 2.7
/// to 7.2 times slower (the chart runs 1/4 in at 160 m/min, the builder's
/// figure; camcraft starts at the least any source gives, 30 m/min, the
/// tool maker's chart's), so the feed 2.5 to 3.2 times under the chart's
/// least; the width a tenth of the tool against the chart's 0.10 to 0.16,
/// the 1/2 in's the same 1.27 mm; the full-width depth 0.96 of the chart's
/// at 1/8 in down to 0.17 at 1/2 in, its depth being for its narrow cut.
#[test]
fn presets_in_mild_steel_on_the_mr1_against_its_chart() {
    let mr1 = mr1();
    let by_hand = [
        (3007, 140.0, 0.31, 1.82, 84.0, 46.0),
        (1503, 170.0, 0.63, 1.84, 102.0, 56.0),
        (1002, 235.0, 0.95, 1.58, 141.0, 78.0),
        (751, 257.0, 1.27, 1.09, 154.0, 85.0),
    ];
    for (chart, hand) in CHART_STEEL.iter().zip(by_hand) {
        let w = work_out(&end_mill(chart.d, 4), steel(), Some(("MR-1", &mr1))).unwrap();
        let got = figures(&w);
        assert_eq!(got.0, hand.0, "{}: {got:?}", chart.d);
        for (a, b) in [
            (got.1, hand.1),
            (got.2, hand.2),
            (got.3, hand.3),
            (got.4, hand.4),
            (got.5, hand.5),
        ] {
            assert!(close(a, b, 1e-6), "{}: {got:?} against {hand:?}", chart.d);
        }
        // As cautious as the chart, or more, in each.
        assert!(got.0 <= chart.rpm, "{}", chart.d);
        assert!(got.1 <= chart.feed.1, "{}", chart.d);
        assert!(got.2 <= chart.width + 1e-9, "{}", chart.d);
        assert!(got.3 <= chart.depth, "{}", chart.d);
        assert_eq!(w.preset.ramp_angle, Some(3.0));
        assert!(w.preset.worked_out);
        assert_eq!(w.preset.material, Some(MaterialKind::Steel));
        assert_eq!(w.preset.grade, Some(Grade::Mild));
    }
}

/// The same in aluminium with two flutes, the chart's, by hand: speed 101
/// m/min, the least the sources give, is 10 126, 5 063, 3 375 and 2 531
/// rev/min, the 1/8 in's held to the MR-1's fastest, 8 000; the chip the
/// least, 0.025, 0.051, 0.076 and 0.102 mm, over 0.6 for a tenth of the
/// tool wide, times 2 flutes: 666, 860, 855 and 860 mm/min. A full-width
/// cut half a diameter deep, aluminium's slot: 1.59, 3.18, 4.76 and 6.35
/// mm; 0.083, 0.285, 0.576 and 0.958 N·m a millimetre (kc `800 h^−0.25`),
/// half the spindle's 2.98 N·m at 8 000 rev/min and 4.72 and 4.75 below
/// its rated speed holding it to 17.9, 8.28, 4.12 and 2.48 mm; the bend to
/// 2.55, 2.99, 3.33 and 3.55 mm. So 1.58 (the slot), 2.98, 3.32 (the bend)
/// and 2.47 (the torque).
///
/// Against the chart: the speed the same at 1/8 in and slower from 1/4 in
/// (the chart runs every tool at the spindle's fastest); the feed inside
/// the chart's at 1/8 and 1/4 in and 0.56 and 0.57 of its least at 3/8 and
/// 1/2 in, its speed being 0.42 and 0.32 of the chart's; the width 0.41,
/// 0.50, 0.75 and 1.00 of the chart's; the full-width depth 0.49, 0.47,
/// 0.35 and 0.19 of its.
#[test]
fn presets_in_aluminium_on_the_mr1_against_its_chart() {
    let mr1 = mr1();
    let by_hand = [
        (8000, 666.0, 0.31, 1.58, 399.0, 222.0),
        (5062, 860.0, 0.63, 2.98, 516.0, 286.0),
        (3375, 855.0, 0.95, 3.32, 513.0, 285.0),
        (2531, 860.0, 1.27, 2.47, 516.0, 286.0),
    ];
    for (chart, hand) in CHART_ALUMINIUM.iter().zip(by_hand) {
        let w = work_out(&end_mill(chart.d, 2), aluminium(), Some(("MR-1", &mr1))).unwrap();
        let got = figures(&w);
        assert_eq!(got.0, hand.0, "{}: {got:?}", chart.d);
        for (a, b) in [
            (got.1, hand.1),
            (got.2, hand.2),
            (got.3, hand.3),
            (got.4, hand.4),
            (got.5, hand.5),
        ] {
            assert!(close(a, b, 1e-6), "{}: {got:?} against {hand:?}", chart.d);
        }
        assert!(got.0 <= chart.rpm, "{}", chart.d);
        assert!(got.1 <= chart.feed.1, "{}", chart.d);
        assert!(got.2 <= chart.width + 1e-9, "{}", chart.d);
        assert!(got.3 <= chart.depth, "{}", chart.d);
        assert_eq!(w.preset.ramp_angle, Some(10.0));
        assert_eq!(w.preset.grade, None);
    }
    let small = work_out(&end_mill(INCH / 8.0, 2), aluminium(), Some(("MR-1", &mr1))).unwrap();
    assert_eq!(small.held, Held::Fastest(8000));
    assert!(
        small
            .preset
            .comment
            .contains("is 10126 rev/min: held to the machine's fastest, 8000, 80 m/min"),
        "{}",
        small.preset.comment
    );
}

/// A machine that says nothing of its spindle bounds nothing: a 1/4 in
/// four-flute tool in mild steel is worked out at the metal's speed, 1 503
/// rev/min, and its depth held only by the bend, 1.84 mm, as on the MR-1;
/// and the preset says so. No machine at all is the same, and says so.
#[test]
fn a_machine_that_says_nothing_bounds_nothing() {
    let silent = Machine::default();
    let tool = end_mill(INCH / 4.0, 4);
    let w = work_out(&tool, steel(), Some(("router", &silent))).unwrap();
    assert_eq!(figures(&w).0, 1503);
    assert!(close(figures(&w).3, 1.84, 1e-9));
    assert_eq!(w.spindle, Spindle::Silent);
    assert_eq!(depth_by(&w), Some(DepthBy::Bend(0.025)));
    assert!(
        w.preset.comment.contains(
            "on machine 'router', which says nothing of its spindle: the speed is not held to \
             its range nor the depth to its torque"
        ),
        "{}",
        w.preset.comment
    );
    let none = work_out(&tool, steel(), None).unwrap();
    assert_eq!(none.preset.rpm, w.preset.rpm);
    assert_eq!(none.spindle, Spindle::NoMachine);
    assert!(none.preset.comment.contains("with no machine"));
}

/// A machine that says its power but neither the speed it has it from nor
/// its fastest gives no torque to hold anything to, and a preset worked out
/// on it says so, for an end mill and a drill alike, not that the machine
/// does not say its power.
#[test]
fn a_power_with_no_speed_to_rate_it_at_is_said() {
    let unrated = Machine {
        power: Some(2.2),
        ..Machine::default()
    };
    let on = Some(("spindle", &unrated));
    let said = "on machine 'spindle', which says its power but not the speed it has it from, so \
                nothing is held to its torque.";
    let w = work_out(&end_mill(INCH / 4.0, 4), steel(), on).unwrap();
    assert_eq!(w.spindle, Spindle::PowerNoSpeed);
    assert_eq!(depth_by(&w), Some(DepthBy::Bend(0.025)));
    assert!(w.preset.comment.contains(said), "{}", w.preset.comment);
    let d = work_out(&drill(10.0, ToolMaterial::Hss), steel(), on).unwrap();
    assert_eq!(d.spindle, Spindle::PowerNoSpeed);
    assert_eq!(d.drill().unwrap().by, FeedBy::Sources);
    assert!(d.preset.comment.contains(said), "{}", d.preset.comment);
}

/// On the benchtop mill, 80 to 5 000 rev/min and no power said: a 1/4 in
/// two-flute tool in aluminium wants 5 063 rev/min and is held to 5 000,
/// 99.7 m/min; its feed `0.051 / 0.6 · 2 · 5000` = 850; its depth not held
/// to a torque it
/// does not say, the bend's 2.98 mm. In mild steel, 1 503 rev/min is
/// inside its range and nothing holds it.
#[test]
fn on_the_benchtop_mill() {
    let bench = preset("Benchtop mill");
    let w = work_out(
        &end_mill(INCH / 4.0, 2),
        aluminium(),
        Some(("benchtop mill", &bench)),
    )
    .unwrap();
    assert_eq!(w.held, Held::Fastest(5000));
    let got = figures(&w);
    assert_eq!(got.0, 5000);
    assert!(close(got.1, 850.0, 1e-9), "{got:?}");
    assert!(close(got.3, 2.98, 1e-9), "{got:?}");
    assert_eq!(w.spindle, Spindle::NoPower);
    assert!(w.preset.comment.contains("which does not say its power"));
    let s = work_out(
        &end_mill(INCH / 4.0, 4),
        steel(),
        Some(("benchtop mill", &bench)),
    )
    .unwrap();
    assert_eq!((s.held, figures(&s).0), (Held::No, 1503));
}

/// A machine whose slowest speed is past the most the sources give says so:
/// a 6 mm HSS end mill in mild steel wants 30 m/min, 1 591 rev/min; on a
/// spindle of 6 000 to 24 000 rev/min it turns at 6 000, π · 6 · 6 000 /
/// 1 000 = 113 m/min, past the 37 m/min the sources give HSS at most, and
/// the preset says the tool will not last there. A 6 mm HSS drill, 15.2
/// m/min, the same. Held up to a slowest still inside the band, it is not
/// past it.
#[test]
fn a_slowest_speed_past_the_band_is_said() {
    let router = Machine {
        min_rpm: Some(6000),
        max_rpm: Some(24_000),
        ..Machine::default()
    };
    let on = Some(("router", &router));
    let hss = ToolSpec {
        material: Some(ToolMaterial::Hss),
        ..end_mill(6.0, 4)
    };
    let w = work_out(&hss, steel(), on).unwrap();
    assert_eq!(w.preset.rpm, Some(6000));
    assert_eq!(
        w.held,
        Held::Slowest {
            rpm: 6000,
            past_most: Some(37.0)
        }
    );
    assert!(
        w.preset.comment.contains(
            "is 1592 rev/min: held to the machine's slowest, 6000, 113 m/min, past the most the \
             sources give, 37 m/min: a HSS tool will not last in mild steel at this machine's \
             slowest speed."
        ),
        "{}",
        w.preset.comment
    );
    let drill = work_out(&drill(6.0, ToolMaterial::Hss), steel(), on).unwrap();
    assert!(
        matches!(drill.held, Held::Slowest { rpm: 6000, past_most: Some(most) } if most > 40.0),
        "{:?}",
        drill.held
    );
    assert!(
        drill
            .preset
            .comment
            .contains("a HSS drill will not last in mild steel at this machine's slowest speed."),
        "{}",
        drill.preset.comment
    );
    // Held up to 1 700 rev/min, 32 m/min: inside the band.
    let slow = Machine {
        min_rpm: Some(1700),
        ..router
    };
    let w = work_out(&hss, steel(), Some(("slow", &slow))).unwrap();
    assert_eq!(
        w.held,
        Held::Slowest {
            rpm: 1700,
            past_most: None
        }
    );
}

/// A feed is held to the fastest the machine may be asked for. On an MR-1
/// told 500 mm/min at most, the 1/8 in two-flute tool in aluminium, 666
/// mm/min at its chip, feeds at 500, ramps at 300 and plunges at 166, and
/// says so; told nothing but its top speeds, 400 mm/min across, it is held
/// to the slower of X and Y, 400. A 3 mm carbide drill in mild steel, 480
/// mm/min, is held to 400 too: 0.05 mm a revolution at 8 000 rev/min.
#[test]
fn a_feed_is_held_to_the_machines_fastest() {
    let slow = Machine {
        fastest_feed: Some(500.0),
        ..mr1()
    };
    let on = Some(("slow", &slow));
    let w = work_out(&end_mill(INCH / 8.0, 2), aluminium(), on).unwrap();
    let got = figures(&w);
    assert_eq!((got.1, got.4, got.5), (500.0, 300.0, 166.0), "{got:?}");
    assert_eq!(w.feed_held, Some((666.0, 500.0)));
    assert!(
        w.preset.comment.contains(
            "Its feed, 666 mm/min, is held to the machine's fastest feed, 500 mm/min, so each \
             edge takes a thinner chip than that."
        ),
        "{}",
        w.preset.comment
    );
    let moving = Machine {
        fastest_feed: None,
        motion: Some(camcraft_job::Motion {
            top_speed: [400.0, 600.0, 200.0],
            acceleration: [500.0; 3],
            junction_deviation: 0.01,
        }),
        ..mr1()
    };
    let on = Some(("moving", &moving));
    let w = work_out(&end_mill(INCH / 8.0, 2), aluminium(), on).unwrap();
    assert_eq!(w.preset.feed, Some(400.0));
    let d = work_out(&drill(3.0, ToolMaterial::Carbide), steel(), on).unwrap();
    assert_eq!((d.preset.rpm, d.preset.feed), (Some(8000), Some(400.0)));
    assert_eq!(d.feed_held, Some((480.0, 400.0)));
    assert!(close(d.drill().unwrap().per_rev, 0.05, 1e-12));
    // The MR-1's own 2 540 mm/min holds none of the chart's.
    let mr1 = mr1();
    for d in [INCH / 8.0, INCH / 4.0, INCH * 3.0 / 8.0, INCH / 2.0] {
        let w = work_out(&end_mill(d, 2), aluminium(), Some(("MR-1", &mr1))).unwrap();
        assert_eq!(w.feed_held, None, "{d}");
    }
}

/// A tool far out of its holder is held by its bend. A 6 mm four-flute
/// carbide tool, flutes 12 mm, 40 mm out, in mild steel with no machine:
/// 30 m/min is 1 591 rev/min; the chip 0.015 mm (the builder's at 6 mm) over
/// 0.6, 0.025 mm a tooth, 159 mm/min; a full-width cut a millimetre deep,
/// mean chip 0.0159 mm, kc 4 330 N/mm², asks 0.396 N·m, 132 N at the edge;
/// as a cantilever, 12 mm of it a rod 4.2 mm across (I = 15.27 mm⁴) and 28
/// mm of 6 mm shank (I = 63.62 mm⁴), carbide 600 000 N/mm², it bends `132 /
/// 1.8e6 · (12³ / 15.27 + (40³ − 12³) / 63.62)` = 0.080 mm. So 0.025 mm at
/// 0.312 mm deep: 0.31 mm. Three diameters out, 18 mm, it would be 1.92.
#[test]
fn a_long_stickout_is_cut_back_by_the_bend() {
    let tool = ToolSpec {
        flute_length: Some(12.0),
        stickout: Some(40.0),
        ..end_mill(6.0, 4)
    };
    let w = work_out(&tool, steel(), None).unwrap();
    let got = figures(&w);
    assert_eq!(got.0, 1591);
    assert!(close(got.1, 159.0, 1e-9), "{got:?}");
    assert!(close(got.3, 0.31, 1e-9), "{got:?}");
    assert_eq!(depth_by(&w), Some(DepthBy::Bend(0.025)));
    assert!(
        w.preset
            .comment
            .contains("cut back from 6 mm so it bends the tool, 40 mm out of its holder, no more than 0.025 mm"),
        "{}",
        w.preset.comment
    );
    let short = work_out(&end_mill(6.0, 4), steel(), None).unwrap();
    assert!(close(figures(&short).3, 1.92, 1e-9));
}

/// A preset's comment says what set each figure. A 3 mm carbide tool in
/// mild steel: the sources' least at 3 mm, the builder's 0.005 mm, is under
/// the 0.007 an edge cuts, so the chip is the thinnest, and said so. A 6 mm
/// tool whose flutes, 4 mm, are shorter than mild steel's slot, 6 mm, 40 mm
/// out of its holder: its depth starts at its flutes and is cut back from
/// there by the bend. A chamfer mill, which takes no depth, has no ramp.
#[test]
fn a_comment_says_what_set_each_figure() {
    let small = work_out(&end_mill(3.0, 4), steel(), None).unwrap();
    assert_eq!(small.mill().unwrap().chip_by, FeedBy::Thinnest);
    assert!(close(small.mill().unwrap().chip, metal::THINNEST, 1e-12));
    assert!(
        small.preset.comment.contains(
            "Chip 0.007 mm, the thinnest at which its edges cut, the sources giving less at 3 \
             mm, at 0.3 mm wide"
        ),
        "{}",
        small.preset.comment
    );
    let six = work_out(&end_mill(6.0, 4), steel(), None).unwrap();
    assert_eq!(six.mill().unwrap().chip_by, FeedBy::Sources);
    assert!(
        six.preset
            .comment
            .contains("Chip 0.015 mm, the least the sources give at 6 mm, at 0.6 mm wide"),
        "{}",
        six.preset.comment
    );
    let short = ToolSpec {
        flute_length: Some(4.0),
        stickout: Some(40.0),
        ..end_mill(6.0, 4)
    };
    let w = work_out(&short, steel(), None).unwrap();
    assert_eq!(w.mill().unwrap().depth.map(|d| d.wanted), Some(4.0));
    assert_eq!(depth_by(&w), Some(DepthBy::Bend(0.025)));
    assert!(
        w.preset
            .comment
            .contains("cut back from 4 mm so it bends the tool"),
        "{}",
        w.preset.comment
    );
    let chamfer = ToolSpec {
        kind: ToolKind::Cone,
        angle: Some(90.0),
        ..end_mill(12.0, 4)
    };
    let c = work_out(&chamfer, steel(), None).unwrap();
    assert_eq!(c.preset.ramp_angle, None);
    assert_eq!(c.mill().unwrap().depth, None);
    assert!(
        c.preset.comment.ends_with("; no depth or width."),
        "{}",
        c.preset.comment
    );
}

/// What cannot be worked out is said, never given as a figure: a drill
/// whose point is 0° or 180°, which would feed without end; and an end mill
/// so far out of its holder, 150 mm, that even 0.01 mm deep bends it past
/// the limit, which would be a depth of nothing.
#[test]
fn what_cannot_be_worked_out_is_refused() {
    for angle in [0.0, 180.0, f64::NAN] {
        let flat = ToolSpec {
            angle: Some(angle),
            ..drill(6.0, ToolMaterial::Hss)
        };
        assert_eq!(
            work_out(&flat, steel(), None),
            Err(NotWorked::Point),
            "{angle}"
        );
    }
    let far = ToolSpec {
        flute_length: Some(12.0),
        stickout: Some(150.0),
        ..end_mill(6.0, 4)
    };
    let refused = work_out(&far, steel(), None).unwrap_err();
    assert_eq!(refused, NotWorked::Depth(DepthBy::Bend(0.025)));
    assert_eq!(
        refused.to_string(),
        "it cannot cut the metal: even a full-width cut 0.01 mm deep would bend it more than \
         0.025 mm at its stick-out: hold it shorter"
    );
    let near = ToolSpec {
        stickout: Some(40.0),
        ..far
    };
    assert!(work_out(&near, steel(), None).is_ok());
}

/// A tool that says neither what it is made of nor its flutes is taken as
/// carbide with one flute, its feed no more than its chip whatever it has,
/// and the preset says both; an HSS tool takes HSS's speed; a chamfer mill
/// gets a speed and a feed and no depth or width; a drill or a thread mill
/// none, and a wood none.
#[test]
fn what_a_tool_does_not_say_is_taken_cautiously() {
    let w = work_out(&ToolSpec::default(), steel(), None).unwrap();
    assert!(w.tool_assumed && w.mill().unwrap().flutes_assumed);
    // 6 mm: 0.015 / 0.6 · 1 · 1591 = 39.775, rounded down.
    assert_eq!(figures(&w).0, 1591);
    assert!(close(figures(&w).1, 39.0, 1e-9));
    assert!(
        w.preset.comment.contains(
            "for mild steel and a carbide tool with one flute, with no machine: the speed is \
             not held to a spindle's range nor the depth to its torque. The tool does not say \
             what it is made of: taken as carbide. It does not say its flutes: taken as one, so \
             the feed is no more than the chip whatever it has"
        ),
        "{}",
        w.preset.comment
    );
    let hss = work_out(
        &ToolSpec {
            material: Some(ToolMaterial::Hss),
            ..end_mill(6.0, 4)
        },
        steel(),
        None,
    )
    .unwrap();
    // HSS in mild steel, 30 m/min too: the same speed.
    assert_eq!(figures(&hss).0, 1591);
    let chamfer = ToolSpec {
        kind: ToolKind::Cone,
        angle: Some(90.0),
        ..end_mill(12.0, 4)
    };
    let c = work_out(&chamfer, steel(), None).unwrap();
    assert!(c.preset.stepdown.is_none() && c.preset.stepover.is_none());
    // 795 rev/min; 0.048 mm, the least at 12 mm, times 4 and 795: 152.
    assert_eq!(c.preset.rpm, Some(795));
    assert!(close(c.preset.feed.unwrap(), 152.0, 1e-9));
    let thread_mill = ToolSpec {
        kind: ToolKind::ThreadMill,
        pitch: Some(1.0),
        ..ToolSpec::default()
    };
    assert_eq!(
        work_out(&thread_mill, steel(), None),
        Err(NotWorked::Kind(ToolKind::ThreadMill))
    );
    assert_eq!(
        work_out(
            &ToolSpec::default(),
            Material::of(MaterialKind::Hardwood),
            None
        ),
        Err(NotWorked::NotMetal)
    );
}

/// A drill `d` across made of `material`, with a 118° point.
fn drill(d: f64, material: ToolMaterial) -> ToolSpec {
    ToolSpec {
        kind: ToolKind::Drill,
        diameter: d,
        material: Some(material),
        ..ToolSpec::default()
    }
}

/// Drills' presets worked out on the MR-1 (0 to 8 000 rev/min, 2.5 kW from
/// 5 030, so 2.5 · 30 000 / (π · 5 030) = 4.746 N·m below it), by hand:
///
/// - **6 mm HSS in mild steel**: 15.2 m/min, 15 200 / (6π) = 806 rev/min;
///   the least feed a revolution at 6 mm the tool maker's carbon-steel
///   column, 0.071 + (0.119 − 0.071) · 3 / 3.35 = 0.11399 mm (the machine
///   builder's 0.12, the second maker's 0.127); 0.11399 · 806 = 91 mm/min.
///   At 91 / 806 = 0.1129 mm a revolution each lip's chip is 0.0565 · sin 59°
///   = 0.04839 mm, kc = 1 600 · 0.04839^−0.23 = 3 211 N/mm², and the torque
///   3 211 · 0.1129 · 36 / 8 000 = 1.63 N·m, under half of 4.746.
/// - **1/4 in carbide in aluminium**: 70 m/min, 70 000 / (6.35π) = 3 508
///   rev/min; least at 6.35 mm the carbide aluminium drill's, 0.07 + 0.05 ·
///   3.35 / 3.5 = 0.11786 mm; 0.11786 · 3 508 = 413 mm/min; 1.00 N·m.
/// - **10 mm HSS in mild steel, cut back by torque**: 483 rev/min; least the
///   builder's 0.16 mm at 10 mm, which asks 5.93 N·m, over half of 4.746;
///   torque goes as the feed to the 0.77, so 0.16 · (2.373 / 5.93)^(1/0.77)
///   = 0.0487 mm; 0.0487 · 483 = 23.5, 23 mm/min, 0.0476 mm a revolution,
///   which asks 2.33 N·m.
/// - **3 mm carbide in mild steel, held by the spindle**: 80 m/min is
///   8 488 rev/min, held to 8 000; the builder's 0.06 mm at 3 mm; 480
///   mm/min.
/// - **12 mm HSS in tool steel, cut back by torque**: 9.1 m/min, 9 100 /
///   (12π) = 241 rev/min; least the sources' 0.145 mm at 12 mm; half the
///   torque wants 0.0167 mm a revolution, 0.0167 · 241 = 4.03, 4 mm/min,
///   0.0166 mm a revolution, a chip of 0.0071 mm, just over the thinnest,
///   which asks 2.28 N·m.
/// - **16 mm HSS in tool steel, at the thinnest chip**: 9.1 m/min, 181
///   rev/min; half the torque would want under 2 · 0.007 / sin 59° = 0.01633
///   mm a revolution, thinner than an edge cuts: held there, 0.01633 · 181 =
///   2.96, 3 mm/min up, asking 4.05 N·m, more than half, and the comment says
///   so.
///
/// The same figures come out of an arithmetic of their own in the branch's
/// notes, from the tool maker's power formula `Pc = f·vc·D·kc / 240 000`.
#[test]
fn drills_worked_out_on_the_mr1_by_hand() {
    let mr1 = mr1();
    let on = Some(("MR-1", &mr1));
    let alloy_tool = Material {
        grade: Some(Grade::ToolAnnealed),
        ..steel()
    };
    let cases = [
        (drill(6.0, ToolMaterial::Hss), steel(), 806, 91.0, 0.11399),
        (
            drill(INCH / 4.0, ToolMaterial::Carbide),
            aluminium(),
            3508,
            413.0,
            0.11786,
        ),
        (drill(10.0, ToolMaterial::Hss), steel(), 483, 23.0, 0.16),
        (
            drill(3.0, ToolMaterial::Carbide),
            steel(),
            8000,
            480.0,
            0.06,
        ),
        (drill(16.0, ToolMaterial::Hss), alloy_tool, 181, 3.0, 0.181),
        (drill(12.0, ToolMaterial::Hss), alloy_tool, 241, 4.0, 0.145),
    ];
    let mut asks = Vec::new();
    for (tool, material, rpm, feed, wanted) in cases {
        let w = work_out(&tool, material, on).unwrap();
        let what = format!(
            "{} mm {:?}: {}",
            tool.diameter, tool.material, w.preset.comment
        );
        let d = w.drill().unwrap();
        assert_eq!(w.preset.rpm, Some(rpm), "{what}");
        assert_eq!(w.preset.plunge_feed, Some(feed), "{what}");
        assert_eq!(w.preset.feed, Some(feed), "{what}");
        assert!(close(d.wanted, wanted, 1e-5), "{what}: {}", d.wanted);
        assert!(close(d.per_rev, feed / f64::from(rpm), 1e-12), "{what}");
        assert_eq!(w.preset.stepdown, None, "{what}");
        assert_eq!(w.preset.ramp_angle, None, "{what}");
        assert!(w.preset.worked_out);
        asks.push((d.by, d.asks));
    }
    let has = 2.5 * 30_000.0 / (PI * 5030.0);
    assert!(close(asks[0].1, 1.6314, 1e-3), "{asks:?}");
    assert_eq!(asks[0].0, FeedBy::Sources);
    assert!(close(asks[1].1, 1.0016, 1e-3), "{asks:?}");
    assert_eq!(asks[1].0, FeedBy::Sources);
    assert!(close(asks[2].1, 2.3311, 1e-3), "{asks:?}");
    assert!(matches!(asks[2].0, FeedBy::Torque(h) if close(h, has, 1e-9)));
    assert_eq!(asks[3].0, FeedBy::Sources);
    assert!(close(asks[4].1, 4.0543, 1e-3), "{asks:?}");
    assert!(matches!(asks[4].0, FeedBy::ThinnestOverTorque { has: h } if close(h, has, 1e-9)));
    assert!(close(asks[5].1, 2.283, 1e-3), "{asks:?}");
    assert!(matches!(asks[5].0, FeedBy::Torque(h) if close(h, has, 1e-9)));

    // What the comments say.
    let six = work_out(&drill(6.0, ToolMaterial::Hss), steel(), on).unwrap();
    assert_eq!(
        six.preset.comment,
        "Worked out by camcraft for mild steel and a HSS drill with a 118° point, on machine \
         'MR-1'. Speed 15 m/min, the least the sources give: 806 rev/min. Feed 0.113 mm a \
         revolution, the least the sources give at 6 mm: 91 mm/min. Drilling asks 1.63 N·m."
    );
    let three = work_out(&drill(3.0, ToolMaterial::Carbide), steel(), on).unwrap();
    assert!(
        three
            .preset
            .comment
            .contains("is 8488 rev/min: held to the machine's fastest, 8000, 75 m/min."),
        "{}",
        three.preset.comment
    );
    let ten = work_out(&drill(10.0, ToolMaterial::Hss), steel(), on).unwrap();
    assert!(
        ten.preset.comment.contains(
            "cut back from 0.160 mm a revolution, the least the sources give at 10 mm, so \
             drilling asks no more than half the 4.75 N·m"
        ),
        "{}",
        ten.preset.comment
    );
    let sixteen = work_out(&drill(16.0, ToolMaterial::Hss), alloy_tool, on).unwrap();
    assert!(
        sixteen
            .preset
            .comment
            .contains("so it asks 4.05 N·m, more than half"),
        "{}",
        sixteen.preset.comment
    );

    // Torque by the two forms: kc · f · D² / 8000, and the tool maker's
    // power over the speed.
    let (d, f, n) = (6.0, 0.1129, 806.0);
    let kc = 1600.0 * drill_chip(f, 118.0).powf(-0.23);
    let pc = f * (PI * d * n / 1000.0) * d * kc / 240_000.0;
    assert!(close(
        drill_torque(
            d,
            f,
            118.0,
            n,
            Law {
                kc1: 1600.0,
                mc: 0.23
            }
        ),
        pc * 30_000.0 / (PI * n),
        1e-12
    ));
    // A drill that says no material is taken as carbide, and said so; one
    // with no machine is held to nothing.
    let unsaid = ToolSpec {
        material: None,
        ..drill(6.0, ToolMaterial::Hss)
    };
    let w = work_out(&unsaid, steel(), None).unwrap();
    assert_eq!(w.tool, ToolMaterial::Carbide);
    assert!(
        w.preset.comment.contains("taken as carbide"),
        "{}",
        w.preset.comment
    );
    assert!(
        w.preset.comment.contains("with no machine"),
        "{}",
        w.preset.comment
    );
}

/// No drill is fed thinner than an edge cuts, its feed rounded down to a
/// whole mm/min or not: every metal and grade, HSS and carbide, 1 to 25 mm
/// by tenths, on the MR-1. A 12.2 mm HSS drill in annealed tool steel, cut
/// back for the torque to 0.0167 mm a revolution at 237 rev/min, 3.96
/// mm/min, would round down to 3, 0.0127 mm a revolution, its chip 0.0054
/// mm; it is fed at 4, the thinnest, asking 2.39 N·m, more than half the
/// spindle's 4.75, which it says. A 15 mm HSS drill in mild steel likewise:
/// 0.0170 mm a revolution at 322 rev/min is 5.47 mm/min, at 5 its chip
/// would be 0.0067 mm; at 6 it asks 2.55 N·m. (By the arithmetic of its own,
/// 44 of the sweep's drills are fed 1 mm/min faster than they were, each so.)
#[test]
fn no_drill_is_fed_thinner_than_an_edge_cuts() {
    let mr1 = mr1();
    let on = Some(("MR-1", &mr1));
    let mut materials: Vec<Material> = Grade::ALL
        .iter()
        .map(|&g| Material {
            grade: Some(g),
            ..steel()
        })
        .collect();
    materials.extend([aluminium(), Material::of(MaterialKind::Brass)]);
    for material in materials {
        for made in [ToolMaterial::Hss, ToolMaterial::Carbide] {
            for tenths in 10..=250 {
                let d = f64::from(tenths) / 10.0;
                let w = work_out(&drill(d, made), material, on).unwrap();
                let chip = w.drill().unwrap().chip();
                assert!(
                    chip >= metal::THINNEST - 1e-9,
                    "{d} mm {made:?} in {material:?}: {chip} mm, {}",
                    w.preset.comment
                );
            }
        }
    }
    let tool_steel = Material {
        grade: Some(Grade::ToolAnnealed),
        ..steel()
    };
    for (d, material, feed) in [(12.2, tool_steel, 4.0), (15.0, steel(), 6.0)] {
        let w = work_out(&drill(d, ToolMaterial::Hss), material, on).unwrap();
        assert_eq!(w.preset.feed, Some(feed), "{d}: {}", w.preset.comment);
        let by = w.drill().unwrap().by;
        assert!(
            matches!(by, FeedBy::ThinnestOverTorque { .. }),
            "{d}: {by:?}"
        );
        assert!(
            w.preset
                .comment
                .contains(", more than half: a smaller drill first"),
            "{d}: {}",
            w.preset.comment
        );
    }
}

/// A new operation takes the tool's preset for the stock's material; in a
/// metal it has none for, one worked out; else the first, as before, but
/// never one for another material in a metal.
#[test]
fn a_new_operation_takes_the_preset_for_its_material() {
    let preset = |name: &str, kind: Option<MaterialKind>| Preset {
        name: name.into(),
        material: kind,
        rpm: Some(12000),
        ..Preset::default()
    };
    let tool = ToolSpec {
        presets: vec![
            preset("Softwood", Some(MaterialKind::Softwood)),
            preset("Hardwood", Some(MaterialKind::Hardwood)),
            preset("Aluminium", Some(MaterialKind::Aluminium)),
        ],
        flutes: Some(2),
        ..ToolSpec::default()
    };
    let took = |m: Option<Material>| choose(&tool, m, None).map(|t| (t.preset.name.clone(), t.why));
    assert_eq!(
        took(Some(Material::of(MaterialKind::Hardwood))),
        Some(("Hardwood".into(), Why::ForMaterial))
    );
    assert_eq!(took(None), Some(("Softwood".into(), Why::First)));
    assert_eq!(
        took(Some(Material::of(MaterialKind::Mdf))),
        Some(("Softwood".into(), Why::First))
    );
    assert_eq!(
        took(Some(aluminium())),
        Some(("Aluminium".into(), Why::ForMaterial))
    );
    let (name, why) = took(Some(steel())).unwrap();
    assert_eq!(name, "Mild steel, worked out");
    assert!(matches!(why, Why::WorkedOut(_)));
    // Found again by its name, and offered after the tool's own.
    let again = named(&tool, &name, Some(steel()), None).unwrap();
    assert_eq!(again.rpm, Some(1591));
    let offered: Vec<String> = offered(&tool, Some(steel()), None)
        .iter()
        .map(|p| p.name.clone())
        .collect();
    assert_eq!(
        offered,
        [
            "Softwood",
            "Hardwood",
            "Aluminium",
            "Mild steel, worked out"
        ]
    );
    // A drill in steel with only wood's presets takes none of them: its
    // own is worked out.
    let drill = ToolSpec {
        kind: ToolKind::Drill,
        ..tool.clone()
    };
    let took = choose(&drill, Some(steel()), None).unwrap();
    assert_eq!(took.preset.name, "Mild steel, worked out");
    assert!(matches!(took.why, Why::WorkedOut(_)));
    // A preset for steel of another grade is not mild steel's.
    let tool_steel = ToolSpec {
        presets: vec![Preset {
            grade: Some(Grade::ToolAnnealed),
            ..preset("Tool steel", Some(MaterialKind::Steel))
        }],
        ..tool.clone()
    };
    assert!(matches!(
        choose(&tool_steel, Some(steel()), None).unwrap().why,
        Why::WorkedOut(_)
    ));
}

/// What the operation's panel says of the preset it took.
#[test]
fn the_panel_says_which_preset_and_why() {
    let tool = ToolSpec {
        presets: vec![
            Preset {
                name: "Softwood".into(),
                material: Some(MaterialKind::Softwood),
                ..Preset::default()
            },
            Preset {
                name: "Roughing".into(),
                ..Preset::default()
            },
        ],
        ..end_mill(6.0, 4)
    };
    let took = |name: Option<&str>| {
        let mut op = Operation::new("op", StrategySpec::named("adaptive").unwrap());
        op.preset = name.map(str::to_string);
        op
    };
    // What the operation resolves to with the tool: the feeds it is said
    // against.
    let feeds = |op: &Operation| op.resolve(&tool, &Job::default(), None).feeds;
    let line = |name: &str, m: Option<Material>| {
        let op = took(Some(name));
        took_line(&tool, (op.preset.as_deref(), &feeds(&op)), m, None).unwrap()
    };
    assert_eq!(
        line("Softwood", Some(Material::of(MaterialKind::Softwood))),
        "Its values were copied from preset 'Softwood', the tool's for softwood, the stock's \
         material."
    );
    assert_eq!(
        line("Softwood", Some(Material::of(MaterialKind::Hardwood))),
        "Its values were copied from preset 'Softwood', which is for softwood, not the stock's \
         hardwood."
    );
    assert_eq!(
        line("Softwood", None),
        "Its values were copied from preset 'Softwood', for softwood: the stock does not say \
         its material."
    );
    assert_eq!(
        line("Roughing", None),
        "Its values were copied from preset 'Roughing'."
    );
    assert_eq!(
        line("Gone", None),
        "Its values were copied from preset 'Gone', which the tool no longer has."
    );
    // Worked out, it is what it works out to now: the same as the operation
    // took it, said so plainly; the operation's own speed changed since, said.
    let mut op = took(None);
    let mut worked = work_out(&tool, steel(), None).unwrap().preset;
    worked.name = worked_name(&steel());
    op.apply_preset(&worked);
    let worked = took_line(
        &tool,
        (op.preset.as_deref(), &feeds(&op)),
        Some(steel()),
        None,
    )
    .unwrap();
    assert!(
        worked.starts_with(
            "Its values were worked out for mild steel, the tool having no preset for it. As \
             the tool, the stock and the machine are now, it works out to this. Worked out by \
             camcraft for mild steel and a carbide tool with 4 flutes, with no machine"
        ),
        "{worked}"
    );
    op.passes.rpm = op.passes.rpm.map(|r| r + 100);
    let worked = took_line(
        &tool,
        (op.preset.as_deref(), &feeds(&op)),
        Some(steel()),
        None,
    )
    .unwrap();
    assert!(
        worked.contains(
            "it works out to this, but the operation's own spindle speed differs. Worked out"
        ),
        "{worked}"
    );
    op.passes.feed += 50.0;
    let worked = took_line(
        &tool,
        (op.preset.as_deref(), &feeds(&op)),
        Some(steel()),
        None,
    )
    .unwrap();
    assert!(
        worked.contains("but the operation's own spindle speed and feeds differ."),
        "{worked}"
    );
    let none = took(None);
    assert!(took_line(&tool, (None, &feeds(&none)), Some(steel()), None).is_none());
}

/// A default tool on the MR-1 in a new steel job no longer fails CC118: the
/// tool turns at 18 000 rev/min, faster than the MR-1's 8 000, and a new
/// operation made with the preset worked out for it turns at 1 591.
#[test]
fn a_default_tool_on_the_mr1_in_steel_turns_as_it_can() {
    use crate::checks::Level;
    let mut job = crate::test_support::small_job();
    job.layouts[0].stocks[0].material = Some(steel());
    job.put_machine("MR-1", mr1());
    crate::test_support::cut_on(&mut job, "MR-1");
    let tool = ToolSpec::default();
    let (material, machine) = made_in(&job, 0);
    assert_eq!(material, Some(steel()));
    assert_eq!(machine.map(|(n, _)| n), Some("MR-1"));
    let took = choose(&tool, material, machine).unwrap();
    let op = Operation::fresh_for(
        "rough",
        StrategySpec::named("adaptive").unwrap(),
        (Some("t".into()), Some(&tool), Some(&took.preset)),
        camcraft_job::MadeFor::of(&job, 0),
    );
    let rpm = op.passes.rpm.unwrap_or(tool.rpm);
    assert_eq!(rpm, 1591);
    let mut ran = crate::test_support::run_small().result.operations[0].clone();
    let def = &job.spec("MR-1").unwrap();
    let mut level = |rpm| {
        ran.rpm = rpm;
        crate::checks::spindle::findings("MR-1", def, &ran)
            .iter()
            .find(|f| f.code == "CC118")
            .map(|f| f.level)
    };
    assert_eq!(level(tool.rpm), Some(Level::Fail));
    assert_eq!(level(rpm), Some(Level::Pass));
}
