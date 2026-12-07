//! Presets worked out by hand, against the first mill's own chart, and
//! chosen by material ([decision 0083], stage 4).
//!
//! [decision 0083]: ../../../../docs/decisions/0083-metals.md

use super::*;
use camcraft_core::job::{Grade, MaterialKind, Operation, StrategySpec};

use crate::machines::builtin_machine;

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

fn mr1() -> Machine {
    builtin_machine("Langmuir MR-1").unwrap()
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
    assert_eq!(w.depth_by, Some(DepthBy::Bend(0.025)));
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

/// On the benchtop mill, 80 to 5 000 rev/min and no power said: a 1/4 in
/// two-flute tool in aluminium wants 5 063 rev/min and is held to 5 000,
/// 99.7 m/min; its feed `0.051 / 0.6 · 2 · 5000` = 850; its depth not held
/// to a torque it
/// does not say, the bend's 2.98 mm. In mild steel, 1 503 rev/min is
/// inside its range and nothing holds it.
#[test]
fn on_the_benchtop_mill() {
    let bench = builtin_machine("benchtop mill").unwrap();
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
    assert_eq!(w.depth_by, Some(DepthBy::Bend(0.025)));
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

/// A tool that says neither what it is made of nor its flutes is taken as
/// carbide with one flute, its feed no more than its chip whatever it has,
/// and the preset says both; an HSS tool takes HSS's speed; a chamfer mill
/// gets a speed and a feed and no depth or width; a drill or a thread mill
/// none, and a wood none.
#[test]
fn what_a_tool_does_not_say_is_taken_cautiously() {
    let w = work_out(&ToolSpec::default(), steel(), None).unwrap();
    assert!(w.tool_assumed && w.flutes_assumed);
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
    for kind in [ToolKind::Drill, ToolKind::ThreadMill] {
        let tool = ToolSpec {
            kind,
            pitch: Some(1.0),
            ..ToolSpec::default()
        };
        assert_eq!(work_out(&tool, steel(), None), Err(NotWorked::Kind(kind)));
    }
    assert_eq!(
        work_out(
            &ToolSpec::default(),
            Material::of(MaterialKind::Hardwood),
            None
        ),
        Err(NotWorked::NotMetal)
    );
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
    // A drill in steel with only wood's presets takes none of them.
    let drill = ToolSpec {
        kind: ToolKind::Drill,
        ..tool.clone()
    };
    assert!(choose(&drill, Some(steel()), None).is_none());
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
    let line = |name: &str, m: Option<Material>| took_line(&tool, Some(name), m, None).unwrap();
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
    let worked = line("Mild steel, worked out", Some(steel()));
    assert!(
        worked.starts_with(
            "Its values were worked out for mild steel, the tool having no preset for it. \
             Worked out by camcraft for mild steel and a carbide tool with 4 flutes, with no \
             machine"
        ),
        "{worked}"
    );
    assert!(took_line(&tool, None, Some(steel()), None).is_none());
}

/// A default tool on the MR-1 in a new steel job no longer fails CC118: the
/// tool turns at 18 000 rev/min, faster than the MR-1's 8 000, and a new
/// operation made with the preset worked out for it turns at 1 591.
#[test]
fn a_default_tool_on_the_mr1_in_steel_turns_as_it_can() {
    use crate::checks::Level;
    let mut job = crate::test_support::small_job();
    job.stocks[0].material = Some(steel());
    job.machines.insert("MR-1".into(), mr1());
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
        camcraft_core::job::MadeFor::of(&job, 0),
    );
    let rpm = op.passes.rpm.unwrap_or(tool.rpm);
    assert_eq!(rpm, 1591);
    let mut ran = crate::test_support::run_small().result.operations[0].clone();
    let def = &job.machines["MR-1"];
    let mut level = |rpm| {
        ran.rpm = rpm;
        crate::spindle::findings("MR-1", def, &ran)
            .iter()
            .find(|f| f.code == "CC118")
            .map(|f| f.level)
    };
    assert_eq!(level(tool.rpm), Some(Level::Fail));
    assert_eq!(level(rpm), Some(Level::Pass));
}
