use super::*;
use glam::DVec3;

/// An arc is drawn as lines along it, all of them belonging to its move: the
/// playhead, which counts moves, shows them together or not at all.
#[test]
fn an_arc_is_drawn_as_lines_along_it() {
    use crate::view::scene::{Scene, Segment};
    use camcraft_core::path::toolpath::{Arc, MoveKind, MoveRole};
    let straight = Segment {
        a: DVec3::new(-1.0, 0.0, 0.0),
        b: DVec3::new(0.0, 0.0, 0.0),
        kind: MoveKind::Linear,
        role: MoveRole::Cut,
        op: 0,
        feed: Some(600.0),
        ends_at: 0.0,
        paused: 0.0,
        cut: crate::view::scene::Cut::default(),
    };
    let half = Segment {
        a: DVec3::ZERO,
        b: DVec3::new(10.0, 0.0, 0.0),
        kind: MoveKind::Arc(Arc {
            centre: DVec3::new(5.0, 0.0, 0.0),
            axis: DVec3::Z,
            sweep: -std::f64::consts::PI,
        }),
        ..straight
    };
    let scene = Scene {
        segments: vec![straight, half, straight],
        ..Scene::default()
    };
    let (lines, ends) = line_instances(&scene);
    let arc = (ends[1] - ends[0]) as usize;
    assert!(arc > 8, "{arc} lines for a half turn");
    for l in &lines[1..=arc] {
        for p in [l.a, l.b] {
            let r = ((p[0] - 5.0).powi(2) + p[1].powi(2)).sqrt();
            assert!((r - 5.0).abs() < 1e-4, "{p:?} is off the arc");
        }
    }
    assert_eq!(lines_shown(&ends, 0), 0);
    assert_eq!(lines_shown(&ends, 1), 1);
    assert_eq!(lines_shown(&ends, 2), ends[1]);
    assert_eq!(lines_shown(&ends, 9), ends[2]);
    // Half way along in time is half way round.
    let mid = half.point_at(0.5);
    assert!((mid - DVec3::new(5.0, 5.0, 0.0)).length() < 1e-9, "{mid}");
    assert!((half.length() - 5.0 * std::f64::consts::PI).abs() < 1e-9);
}

/// The instance buffer is the scene in order, so the GPU's instance index is
/// the move's place in the program, which is what the playhead compares against.
#[test]
fn line_instances_keep_machine_order_and_roles() {
    use crate::view::scene::{Scene, Segment};
    use camcraft_core::path::toolpath::MoveRole;
    let seg = |x: f64, role, op| Segment {
        a: DVec3::new(x, 0.0, 0.0),
        b: DVec3::new(x + 1.0, 0.0, 0.0),
        kind: camcraft_core::path::toolpath::MoveKind::Linear,
        role,
        op,
        feed: None,
        ends_at: 0.0,
        paused: 0.0,
        cut: crate::view::scene::Cut::default(),
    };
    let scene = Scene {
        segments: vec![
            seg(0.0, MoveRole::Rapid, 0),
            seg(1.0, MoveRole::Cut, 0),
            seg(2.0, MoveRole::Plunge, 1),
        ],
        ..Scene::default()
    };
    let (moves, ends) = line_instances(&scene);
    let got: Vec<(f32, u32, u32)> = moves.iter().map(|m| (m.a[0], m.kind, m.op)).collect();
    assert_eq!(got, vec![(0.0, 1, 0), (1.0, 0, 0), (2.0, 2, 1)]);
    assert_eq!(ends, [1, 2, 3]);
    let lines = [
        Outline {
            a: DVec3::ZERO,
            b: DVec3::X,
            kind: OutlineKind::Stock,
        },
        Outline {
            a: DVec3::ZERO,
            b: DVec3::Z,
            kind: OutlineKind::AxisZ,
        },
        Outline {
            a: DVec3::ZERO,
            b: DVec3::ZERO,
            kind: OutlineKind::Zero,
        },
    ];
    let outline = outline_instances(&lines);
    let kinds: Vec<u32> = outline.iter().map(|o| o.kind).collect();
    assert_eq!(
        kinds,
        [
            kind_of(OutlineKind::Stock),
            kind_of(OutlineKind::AxisZ),
            kind_of(OutlineKind::Zero)
        ]
    );
    // The zero's mark is its axes and its square, and nothing else; a stock
    // with no work zero found has none.
    assert_eq!(zero_mark_of(&lines), 1..3);
    assert_eq!(zero_mark_of(&lines[..1]), 0..0);
}

/// Every kind of line that is not a move has a kind of its own after the
/// moves', within the 32 a mask holds, and its colour at that place.
#[test]
fn every_line_has_a_kind_and_a_colour_of_its_own() {
    let mut all = vec![
        OutlineKind::Stock,
        OutlineKind::Grain,
        OutlineKind::AxisX,
        OutlineKind::AxisY,
        OutlineKind::AxisZ,
        OutlineKind::Zero,
        OutlineKind::AxisUnder,
        OutlineKind::ZeroUnder,
        OutlineKind::Origin,
        OutlineKind::Selected,
        OutlineKind::Hover,
        OutlineKind::Boundary,
        OutlineKind::Limit,
        OutlineKind::Channel,
        OutlineKind::Fixture,
        OutlineKind::Pin,
        OutlineKind::Tab,
        OutlineKind::Ghost,
        OutlineKind::Preview,
    ];
    all.extend(PlaneKind::ALL.map(OutlineKind::Plane));
    assert_eq!(all.len(), LINE_KINDS.len());
    let mut kinds: Vec<u32> = all.iter().map(|o| kind_of(*o)).collect();
    let colors = kind_colors();
    for (o, k) in all.iter().zip(&kinds) {
        assert!(*k as usize >= MOVE_KINDS && (*k as usize) < KINDS, "{o:?}");
        let want = LINE_KINDS.iter().find(|l| l.outline == *o).unwrap().drawn();
        assert_eq!(colors[*k as usize], linear_rgba(want, 1.0), "{o:?}");
    }
    kinds.sort_unstable();
    kinds.dedup();
    assert_eq!(kinds.len(), all.len(), "a kind each");
    for (i, role) in theme::ROLES.iter().enumerate() {
        assert_eq!(theme::role_index(*role) as usize, i);
        assert_eq!(colors[i], linear_rgba(theme::role_srgb(*role), 1.0));
    }
}

/// The stock's outline, the axes and the fixtures' clearances show as ticked,
/// picks and planes always,
/// and moves by role; picks and the boundary are drawn wide.
#[test]
fn what_shows_is_what_is_ticked() {
    let bit = |o: OutlineKind| 1u32 << kind_of(o);
    let view = View {
        roles: 0b101,
        stock: false,
        origin: true,
        fixtures: false,
        tabs: false,
        ..View::default()
    };
    let shown = kinds_shown(&view);
    assert_eq!(shown & 0xff, 0b101);
    assert_eq!(shown & bit(OutlineKind::Stock), 0);
    assert_eq!(shown & bit(OutlineKind::Fixture), 0);
    assert_eq!(shown & bit(OutlineKind::Pin), 0, "with the fixtures");
    assert_eq!(shown & bit(OutlineKind::Tab), 0, "as ticked");
    assert_ne!(shown & bit(OutlineKind::AxisY), 0);
    for o in [
        OutlineKind::Selected,
        OutlineKind::Channel,
        OutlineKind::Plane(PlaneKind::Retract),
    ] {
        assert_ne!(shown & bit(o), 0, "{o:?}");
    }
    let all = kinds_shown(&View {
        stock: true,
        fixtures: true,
        tabs: true,
        ..view
    });
    assert_eq!(
        kinds_shown(&View { tabs: true, ..view }) & bit(OutlineKind::Stock),
        0,
        "the tabs alone, the stock's outline off"
    );
    assert_ne!(
        kinds_shown(&View {
            stock: true,
            ..view
        }) & bit(OutlineKind::Stock),
        0
    );
    assert_eq!(
        kinds_shown(&View {
            stock: true,
            ..view
        }) & bit(OutlineKind::Tab),
        0,
        "the stock's outline without the tabs"
    );
    assert_ne!(all & bit(OutlineKind::Stock), 0);
    assert_ne!(all & bit(OutlineKind::Tab), 0);
    assert_ne!(all & bit(OutlineKind::Fixture), 0);
    assert_ne!(all & bit(OutlineKind::Pin), 0);

    let constants = wgsl_constants();
    // A move's width once; the stock's outline and its grain the same; the
    // zero's axes three times and its square eight, what lies under each
    // twice more; picks, the boundary, the pins and the tabs twice; the rest
    // once.
    let mut widths = [1.0_f32; KINDS];
    for (o, w) in [
        (OutlineKind::AxisX, 3.0),
        (OutlineKind::AxisY, 3.0),
        (OutlineKind::AxisZ, 3.0),
        (OutlineKind::Zero, 8.0),
        (OutlineKind::AxisUnder, 5.0),
        (OutlineKind::ZeroUnder, 10.0),
        (OutlineKind::Selected, 2.0),
        (OutlineKind::Hover, 2.0),
        (OutlineKind::Boundary, 2.0),
        (OutlineKind::Pin, 2.0),
        (OutlineKind::Tab, 2.0),
    ] {
        widths[kind_of(o) as usize] = w;
    }
    let list: Vec<String> = widths.iter().map(|w| format!("{w:?}")).collect();
    assert!(
        constants.contains(&format!("array<f32, {KINDS}>({});", list.join(", "))),
        "{constants}"
    );
    // The grain alone lies on a face of the block.
    assert!(
        constants.contains(&format!(
            "ON_FACE_KINDS: u32 = {}u;",
            bit(OutlineKind::Grain)
        )),
        "{constants}"
    );
    // What lies under the zero's mark is drawn behind it.
    assert!(
        constants.contains(&format!(
            "UNDER_KINDS: u32 = {}u;",
            bit(OutlineKind::AxisUnder) | bit(OutlineKind::ZeroUnder)
        )),
        "{constants}"
    );
    assert!(constants.contains(&format!("LINE_KINDS: u32 = {KINDS}u;")));
    assert!(constants.contains("MOVE_KINDS: u32 = 8u;"));
}

/// Each move carries its class under every measure, and the shader is told
/// how many classes a measure has, the colour of each, and which are drawn
/// wide, measure after measure.
#[test]
fn a_moves_classes_go_with_it_to_the_shader() {
    use crate::view::scene::{Contact, Cut, OpSpan, Scene, Segment};
    use crate::view::shading::{ColorBy, MEASURES, SHADES, packed};
    use camcraft_core::path::toolpath::{MoveKind, MoveRole};
    let cut = Cut {
        contact: Contact::Material,
        chip: Some(0.2),
        by_state: [0.0, 0.0, 1.0],
        depth: 1.0,
        reached: Some(1000.0),
        ..Cut::default()
    };
    let s = Segment {
        a: DVec3::ZERO,
        b: DVec3::X,
        kind: MoveKind::Linear,
        role: MoveRole::Cut,
        op: 0,
        feed: Some(1000.0),
        ends_at: 0.0,
        paused: 0.0,
        cut,
    };
    let scene = Scene {
        segments: vec![s],
        ops: vec![OpSpan {
            name: "rough".into(),
            tool: None,
            first: 0,
            count: 1,
            cutter: Vec::new(),
            asked: None,
            diameter: 6.0,
            chips: None,
            power: None,
            sense: None,
            grain: None,
            eased: None,
            walls: None,
            ways: None,
        }],
        ..Scene::default()
    };
    let (lines, _) = line_instances(&scene);
    assert_eq!(lines[0].shade, packed(&s, 6.0));
    assert_eq!(lines[0].shade & 0xf, 4, "thick");
    let constants = wgsl_constants();
    assert!(constants.contains(&format!("SHADES: u32 = {SHADES}u;")));
    assert!(constants.contains(&format!("SHADE_SLOTS: u32 = {SHADE_SLOTS}u;")));
    let wide = wide_shades();
    for (m, by) in MEASURES.iter().enumerate() {
        for shade in 0..SHADES {
            let bit = ((wide >> (m * SHADES + shade)) & 1) == 1;
            assert_eq!(bit, by.wide(u8::try_from(shade).unwrap()), "{by:?} {shade}");
        }
    }
    assert!(constants.contains(&format!("WIDE_SHADES: u32 = {wide}u;")));
    let colours = shade_colors();
    assert_eq!(
        colours[SHADES + 4],
        linear_rgba(ColorBy::Speed.shade_srgb(4), 1.0)
    );
}

/// An operation shown alone is passed as one more than its index, however
/// far down the setup it is, and none as zero.
#[test]
fn an_operation_shown_alone_is_passed_whole() {
    let alone = |only| {
        only_op(&View {
            only,
            ..View::default()
        })
    };
    assert_eq!(alone(None), 0);
    assert_eq!(alone(Some(0)), 1);
    assert_eq!(alone(Some(40)), 41);
}

/// The grain is the stock outline's colour faded towards the view's
/// background: on the system's dark ground and on light ones alike it is
/// nearer the ground than the outline is, and not the ground itself.
#[test]
fn the_grain_is_fainter_than_the_outline_on_any_ground() {
    let apart = |a: [u8; 3], b: [u8; 3]| {
        a.iter()
            .zip(b)
            .map(|(x, y)| (i32::from(*x) - i32::from(y)).abs())
            .sum::<i32>()
    };
    let grain = LINE_KINDS
        .iter()
        .find(|l| l.outline == OutlineKind::Grain)
        .unwrap();
    assert!(grain.faint && grain.color == theme::MATERIAL);
    for ground in [theme::Palette::CAMCRAFT.bg, [0xFF; 3], [0xEF, 0xF1, 0xF5]] {
        let drawn = theme::mix(ground, grain.color, theme::HINT);
        let (faint, outline) = (apart(drawn, ground), apart(theme::MATERIAL, ground));
        assert!(
            faint > 0 && faint < outline,
            "{ground:?}: {faint} against {outline}"
        );
    }
}
