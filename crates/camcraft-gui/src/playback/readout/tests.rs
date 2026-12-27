use super::*;
use crate::view::scene::{Chipped, Cut, OpChips};
use camcraft_core::job::Material;
use camcraft_core::job::chip_window::Window;
use camcraft_core::load::ByState;
use camcraft_core::path::toolpath::{MoveKind, MoveRole};
use glam::DVec3;

/// A move ending at `ends_at` seconds, at `feed`, with `cut` what the tool did.
fn seg(role: MoveRole, feed: Option<f64>, ends_at: f64, cut: Cut) -> Segment {
    Segment {
        a: DVec3::ZERO,
        b: DVec3::X,
        kind: MoveKind::Linear,
        role,
        op: 0,
        feed,
        ends_at,
        paused: 0.0,
        cut,
    }
}

/// A 3/8 in bit's chips, worked out.
fn chips() -> Chipped {
    Some(Ok(OpChips {
        window: Window::for_bit(MaterialKind::Hardwood, None, None, 9.525).unwrap(),
        tool_assumed: false,
        machine: true,
        seconds: ByState::default(),
        length: ByState::default(),
        largest: None,
        by_thickness: Vec::new(),
    }))
}

/// A program of a rapid and two cuts, by an operation with `chips`, timed
/// on machine 'router' where `machine`.
fn scene(chips: Chipped, machine: bool, cut: Cut) -> Scene {
    let air = Cut {
        contact: Contact::Air,
        reached: Some(12000.0),
        ..Cut::default()
    };
    Scene {
        segments: vec![
            seg(MoveRole::Rapid, None, 6.0, air),
            seg(MoveRole::Cut, Some(5842.0), 18.0, cut),
            seg(MoveRole::Cut, Some(5842.0), 1688.0, cut),
        ],
        ops: vec![OpSpan {
            name: "rough".into(),
            tool: None,
            first: 0,
            count: 3,
            cutter: Vec::new(),
            asked: None,
            diameter: 9.525,
            chips,
            power: None,
            sense: None,
            grain: None,
            eased: None,
            walls: None,
            ways: None,
        }],
        machine: machine.then(|| "router".into()),
        ..Scene::default()
    }
}

/// A side cut a fifth of the bit wide, 9.8 mm deep, its chip 0.071 mm and
/// most of its time under the window, at 2 690 of 5 842 mm/min, taking
/// 2 000 mm³ in its 12 s.
fn cutting() -> Cut {
    Cut {
        contact: Contact::Material,
        reached: Some(2690.0),
        chip: Some(0.071),
        by_state: [9.0, 1.0, 0.0],
        depth: 9.8,
        arc: (1.0f32 - 2.0 * 0.19).acos(),
        full_width_depth: 0.0,
        removed: 2000.0,
        share: 1.0,
        rate: 10_000.0,
        power: None,
        bend: None,
        grain: None,
    }
}

/// Cutting: the kind in its colour, the speed reached of the set feed, the
/// chip against the window with where most of its time falls, how deep and
/// how wide, what it takes a minute, and the time on the machine.
#[test]
fn a_cut_says_what_the_tool_does() {
    let scene = scene(chips(), true, cutting());
    let at = Playhead {
        shown: 1,
        fraction: 0.5,
    };
    let f = figures(&scene, at, Measure::Metric).unwrap();
    assert_eq!(f.kind, ("Cut".into(), roles::role_srgb(MoveRole::Cut)));
    assert_eq!(f.speed, "2,690 of 5,842 mm/min");
    let ChipFigure::Chip {
        text,
        state,
        shares,
    } = &f.chip
    else {
        panic!("{:?}", f.chip);
    };
    assert_eq!(text, "0.071 mm, under 0.15 to 0.199");
    assert_eq!(*state, Some(State::Below));
    assert!((shares[0] - 0.9).abs() < 1e-6 && (shares[1] - 0.1).abs() < 1e-6);
    assert_eq!(f.cut.as_deref(), Some("9.8 mm deep, 19% of the bit wide"));
    assert_eq!(f.removal.as_deref(), Some("10.0 cm³/min"));
    assert_eq!(f.time, "0:12 of 28:08, on machine 'router'");
    // Which operation, its tool where it names one, which move of how many,
    // and the tip half-way along the move from the origin to X 1 mm.
    assert_eq!(f.operation, "rough");
    assert_eq!(f.tool, None);
    assert_eq!(f.step, "2 of 3");
    assert_eq!(f.position, "X0.5 Y0 Z0 mm");
    assert_eq!(
        f.material,
        "hardwood, because the stock's material is not set"
    );
    let mut named = scene_without_machine();
    named.ops[0].tool = Some("rough-3/8-flat".into());
    let f = figures(&named, at, Measure::Metric).unwrap();
    assert_eq!(f.tool.as_deref(), Some("rough-3/8-flat, 9.525 mm across"));
    named.material = Some(Material::of(MaterialKind::Mdf));
    let f = figures(&named, at, Measure::Metric).unwrap();
    assert_eq!(f.material, "MDF", "as the stock says");
    // A steel by its grade, and what was taken where it or the tool does
    // not say.
    named.material = Some(Material::of(MaterialKind::Steel));
    if let Some(Ok(c)) = named.ops[0].chips.as_mut() {
        c.window = Window::for_bit(MaterialKind::Steel, None, None, 9.525).unwrap();
        c.tool_assumed = true;
    }
    let f = figures(&named, at, Measure::Metric).unwrap();
    assert_eq!(
        f.material,
        "mild steel, because the stock's grade is not set. The tool is taken as carbide, because its material is not set"
    );
    named.material = Some(Material {
        grade: Some(camcraft_core::job::Grade::AlloyPreHardened),
        ..Material::of(MaterialKind::Steel)
    });
    if let Some(Ok(c)) = named.ops[0].chips.as_mut() {
        c.tool_assumed = false;
    }
    let f = figures(&named, at, Measure::Metric).unwrap();
    assert_eq!(f.material, "pre-hardened alloy steel");
    // In inches, and at the set feeds where no machine says how it moves.
    let plain = scene_without_machine();
    let f = figures(&plain, at, Measure::Imperial).unwrap();
    assert_eq!(f.speed, "230.0 in/min set");
    assert_eq!(f.cut.as_deref(), Some("0.386 in deep, 19% of the bit wide"));
    assert!(f.time.ends_with(", at the set feeds"), "{}", f.time);
    let ChipFigure::Chip { text, .. } = &f.chip else {
        panic!("{:?}", f.chip);
    };
    // 9.8 mm deep is past a diameter, and the most a little less.
    assert_eq!(text, "0.0028 in, under 0.00591 to 0.00782");
}

/// The findings shown are the move under way's, and where the playhead
/// stands at a move's end, as going to a finding leaves it, that move's.
#[test]
fn the_findings_shown_are_where_the_tool_is() {
    let scene = scene(chips(), true, cutting());
    let half = Playhead {
        shown: 1,
        fraction: 0.5,
    };
    assert_eq!(found_moves(&scene, half), [Some(1), None], "under way");
    assert_eq!(
        found_moves(&scene, Playhead::at(2)),
        [Some(2), Some(1)],
        "at the end of move 1, the start of move 2"
    );
    assert_eq!(found_moves(&scene, Playhead::at(0)), [Some(0), None]);
    assert_eq!(
        found_moves(&scene, Playhead::at(3)),
        [Some(2), None],
        "at the end of the program, its last move, once"
    );
}

/// [`cutting`], at the set feeds.
fn scene_without_machine() -> Scene {
    scene(
        chips(),
        false,
        Cut {
            reached: None,
            ..cutting()
        },
    )
}

/// A move whose largest chip is in the window but most of whose time is
/// under it says both; a slot says it is full width.
#[test]
fn a_chip_says_where_most_of_its_time_falls() {
    let cut = Cut {
        chip: Some(0.17),
        full_width_depth: 9.8,
        ..cutting()
    };
    let f = figures(&scene(chips(), true, cut), Playhead::at(2), Measure::Metric).unwrap();
    let ChipFigure::Chip { text, .. } = &f.chip else {
        panic!("{:?}", f.chip);
    };
    assert_eq!(text, "up to 0.17 mm, mostly under 0.15 to 0.199");
    assert_eq!(f.cut.as_deref(), Some("9.8 mm deep, full width"));
}

/// A chip under the window by less than a thousandth is printed to as many
/// places as tell it from the window's end, so it never reads as the end.
#[test]
fn a_chip_near_the_window_is_told_from_its_end() {
    let cut = Cut {
        chip: Some(0.124),
        by_state: [10.0, 0.0, 0.0],
        depth: 3.0,
        ..cutting()
    };
    let mut scene = scene(chips(), true, cut);
    scene.ops[0].diameter = 6.0;
    if let Some(Ok(c)) = &mut scene.ops[0].chips {
        c.window =
            Window::for_bit(camcraft_core::job::MaterialKind::Hardwood, None, None, 6.0).unwrap();
    }
    let f = figures(&scene, Playhead::at(2), Measure::Metric).unwrap();
    let ChipFigure::Chip { text, .. } = &f.chip else {
        panic!("{:?}", f.chip);
    };
    assert_eq!(text, "0.124 mm, under 0.1245 to 0.1745");
}

/// In air: the cutting figures are blank, and the chip says in air; a
/// rapid's speed is what the machine reaches on it.
#[test]
fn in_air_the_cutting_figures_are_blank() {
    let scene = scene(chips(), true, cutting());
    let f = figures(&scene, Playhead::default(), Measure::Metric).unwrap();
    assert_eq!(f.kind.0, "Rapid");
    assert_eq!(f.chip, ChipFigure::InAir);
    assert_eq!((f.cut, f.removal), (None, None));
    assert_eq!(f.speed, "12,000 mm/min, rapid");
    assert!(f.time.starts_with("0:00 of "), "{}", f.time);
}

/// A fed move of a micron, or of none, read as meeting nothing ahead of it,
/// is not said to be in air: the tool stands where the moves either side
/// cut, and the move takes too little to cut, whatever its tool says.
#[test]
fn a_move_of_almost_nothing_is_not_in_air() {
    for (to, said) in [
        (
            DVec3::new(0.001, 0.0, 0.0),
            "none, because it moves 0.001 mm, which is too little to cut",
        ),
        (
            DVec3::ZERO,
            "none, because it does not move, which is too little to cut",
        ),
    ] {
        let mut s = scene(Some(Err(Unknown::Flutes)), true, cutting());
        s.segments[2].b = to;
        s.segments[2].cut = Cut {
            contact: Contact::Air,
            ..Cut::default()
        };
        let f = figures(&s, Playhead::at(2), Measure::Metric).unwrap();
        assert_eq!(f.chip, ChipFigure::None(said.into()));
    }
    // A rapid is in air, however short.
    let mut s = scene(chips(), true, cutting());
    s.segments[0].b = DVec3::ZERO;
    let f = figures(&s, Playhead::default(), Measure::Metric).unwrap();
    assert_eq!(f.chip, ChipFigure::InAir);
}

/// A tool that does not say its flutes, an operation with no spindle speed
/// and a run that did not read what the tool met each say why there is no
/// chip; how deep and wide it cut is still said where it was read.
#[test]
fn no_chip_says_why() {
    let at = Playhead::at(2);
    for (chips, why) in [
        (
            Some(Err(Unknown::Flutes)),
            "none, because the tool's flutes are not set",
        ),
        (
            Some(Err(Unknown::Spindle)),
            "none, because the operation has no spindle speed",
        ),
        (None, "not read on this run"),
    ] {
        let cut = Cut {
            chip: None,
            by_state: [0.0; 3],
            ..cutting()
        };
        let f = figures(&scene(chips, true, cut), at, Measure::Metric).unwrap();
        assert_eq!(f.chip, ChipFigure::None(why.into()));
        assert_eq!(f.cut.as_deref(), Some("9.8 mm deep, 19% of the bit wide"));
    }
    let unread = Cut::default();
    let f = figures(&scene(None, true, unread), at, Measure::Metric).unwrap();
    assert_eq!(f.chip, ChipFigure::None("not read on this run".into()));
    assert_eq!(f.cut, None);
}

/// The move the playhead is on is the one under way, and at the end the
/// last; before any, none.
#[test]
fn the_move_is_the_one_under_way() {
    let scene = scene(chips(), true, cutting());
    assert_eq!(under(&scene, Playhead::default()), Some(0));
    assert_eq!(under(&scene, Playhead::at(2)), Some(2));
    assert_eq!(under(&scene, Playhead::at(3)), Some(2));
    assert_eq!(under(&Scene::default(), Playhead::default()), None);
}

/// What a 3/8 in tool asks at 8000 rev/min, on a spindle of `spindle_kw`
/// kW there where given.
fn op_power(spindle_kw: Option<f64>) -> crate::view::scene::OpPower {
    use camcraft_core::job::{ToolSpec, torque};
    use camcraft_core::load::power::{Beam, Law};
    crate::view::scene::OpPower {
        rpm: 8000.0,
        law: Law::of(Some(Material::of(MaterialKind::Steel))).unwrap(),
        beam: Beam::of(&ToolSpec {
            diameter: 9.525,
            ..ToolSpec::default()
        }),
        spindle: spindle_kw.map(|kw| torque(kw, 8000.0)),
        spindle_kw,
        bend_limit: 0.025,
        most: None,
        typical: None,
        most_bend: None,
        seconds: 12.0,
        unworked: 0.0,
        over_spindle: 0.0,
        over_bend: 0.0,
    }
}

/// In a metal, the panel says the power a move asks, its torque and its
/// share of the spindle's, and how far it bends the tool: 1.07 kW at 8000
/// rev/min is 1.07 · 30 000 / (π · 8000) = 1.28 N·m, 43% of the 2.98 N·m a
/// spindle of 2.5 kW has there. In wood the rows are left out; in air they
/// are blank; where it is not worked out, the panel says why.
#[test]
fn a_cut_in_a_metal_says_what_it_asks() {
    let at = Playhead {
        shown: 1,
        fraction: 0.5,
    };
    let metal = |cut: Cut, power: crate::view::scene::Powered| {
        let mut s = scene(chips(), true, cut);
        s.material = Some(Material::of(MaterialKind::Steel));
        s.ops[0].power = power;
        s
    };
    let asked = Cut {
        power: Some(1.07),
        bend: Some(0.042),
        ..cutting()
    };
    let f = figures(
        &metal(asked, Some(Ok(op_power(Some(2.5))))),
        at,
        Measure::Metric,
    )
    .unwrap();
    assert_eq!(
        f.power,
        Some(PowerFigure {
            power: Some("1.07 kW, 1.28 N·m, 43% of the spindle".into()),
            bend: Some("0.042 mm at the tip".into()),
        })
    );
    // A machine that does not say its power: no share.
    let f = figures(&metal(asked, Some(Ok(op_power(None)))), at, Measure::Metric).unwrap();
    assert_eq!(f.power.unwrap().power.as_deref(), Some("1.07 kW, 1.28 N·m"));
    // Straight down, nothing bends it.
    let down = Cut {
        bend: Some(0.0),
        ..asked
    };
    let f = figures(&metal(down, Some(Ok(op_power(None)))), at, Measure::Metric).unwrap();
    assert_eq!(
        f.power.unwrap().bend.as_deref(),
        Some("none, straight down")
    );
    // Its end alone, not worked out; a tool that does not say its flutes;
    // not read.
    let said = |cut: Cut, power| {
        figures(&metal(cut, power), at, Measure::Metric)
            .unwrap()
            .power
            .unwrap()
            .power
            .unwrap()
    };
    assert_eq!(
        said(cutting(), Some(Ok(op_power(None)))),
        "its end alone, not worked out"
    );
    assert_eq!(
        said(asked, Some(Err(Unknown::Flutes))),
        "none, because the tool's flutes are not set"
    );
    assert_eq!(said(asked, None), "not read on this run");
    // In air, blank.
    let s = metal(asked, Some(Ok(op_power(None))));
    let f = figures(&s, Playhead::at(0), Measure::Metric).unwrap();
    assert_eq!(
        f.power,
        Some(PowerFigure {
            power: None,
            bend: None
        })
    );
    // In wood, or a stock that does not say, no rows at all.
    let mut wood = scene(chips(), true, asked);
    assert_eq!(figures(&wood, at, Measure::Metric).unwrap().power, None);
    wood.material = Some(Material::of(MaterialKind::Hardwood));
    assert_eq!(figures(&wood, at, Measure::Metric).unwrap().power, None);
}
