use super::*;
use crate::ui::drawn::drawn;

/// A tool of `kind` with one preset, `preset`.
fn with_preset(kind: ToolKind, preset: Preset) -> ToolSpec {
    ToolSpec {
        kind,
        diameter: 6.0,
        presets: vec![preset],
        ..ToolSpec::default()
    }
}

/// A preset that is not for a steel and still has a grade, as a read-only
/// tool's may, is drawn as it is: drawing it changes nothing.
#[test]
fn drawing_a_preset_leaves_its_grade() {
    let mut tool = with_preset(
        ToolKind::Flat,
        Preset {
            name: "Hard".into(),
            material: Some(MaterialKind::Hardwood),
            grade: Some(Grade::Mild),
            ..Preset::default()
        },
    );
    let before = tool.clone();
    drawn(|ui| {
        ui.add_enabled_ui(false, |ui| {
            preset_card(ui, &mut tool, 0, Measure::Metric, &[]);
        });
    });
    assert_eq!(tool, before);
}

/// A preset that gives no spindle speed turns at the tool's: its surface
/// speed and chip load are worked out at that, for a cutter as for a drill.
#[test]
fn a_preset_with_no_speed_reads_the_tools() {
    for kind in [ToolKind::Flat, ToolKind::Drill] {
        let mut tool = with_preset(
            kind,
            Preset {
                name: "Any".into(),
                feed: Some(1000.0),
                plunge_feed: Some(300.0),
                ..Preset::default()
            },
        );
        tool.flutes = Some(2);
        let text = drawn(|ui| preset_card(ui, &mut tool, 0, Measure::Metric, &[]));
        assert!(!text.contains("needs a spindle speed"), "{kind:?}: {text}");
        assert_eq!(tool.presets[0].rpm, None, "{kind:?}: drawn, not set");
    }
}

/// A drill's preset shows what a drilling takes from it, its speed and its
/// feed down, and none of what only a cutter's operations read; a cutter's
/// shows them all.
#[test]
fn a_drills_preset_shows_what_a_drilling_reads() {
    let cutters_only = [
        &feeds::CUTTING_FEED,
        &feeds::CHIP_LOAD,
        &lib::PRESET_RAMP_FEED,
        &lib::PRESET_RAMP_ANGLE,
        &pass::STEPDOWN,
        &pass::STEPOVER,
        &lib::PRESET_STOCK_TO_LEAVE,
    ];
    let both = [
        &lib::PRESET_SPINDLE,
        &feeds::SURFACE_SPEED,
        &feeds::PLUNGE_FEED,
    ];
    for kind in [ToolKind::Flat, ToolKind::Drill] {
        let mut tool = with_preset(
            kind,
            Preset {
                name: "Any".into(),
                rpm: Some(3000),
                ..Preset::default()
            },
        );
        let text = drawn(|ui| preset_card(ui, &mut tool, 0, Measure::Metric, &[]));
        let lines: Vec<&str> = text.lines().collect();
        for topic in both {
            assert!(lines.contains(&topic.title), "{kind:?}: {}", topic.title);
        }
        for topic in cutters_only {
            assert_eq!(
                lines.contains(&topic.title),
                kind != ToolKind::Drill,
                "{kind:?}: {}",
                topic.title
            );
        }
    }
}

/// A cone's 90° does not become a drill's point, nor a drill's point a
/// thread mill's profile: a kind changed takes the new kind's own angle.
#[test]
fn a_new_kind_takes_its_own_angle() {
    let mut tool = ToolSpec {
        kind: ToolKind::Cone,
        angle: Some(90.0),
        ..ToolSpec::default()
    };
    tool.kind = ToolKind::Drill;
    kind_changed(&mut tool);
    assert_eq!(tool.point_angle(), Some(DRILL_POINT));
    tool.angle = Some(135.0);
    tool.kind = ToolKind::ThreadMill;
    kind_changed(&mut tool);
    assert_eq!(tool.thread_profile(), THREAD_PROFILE);
    tool.angle = Some(55.0);
    tool.kind = ToolKind::Cone;
    kind_changed(&mut tool);
    assert_eq!(tool.angle, Some(90.0));
}

/// A preset's material chosen or reset away from a steel lets go of its
/// grade; one still for a steel, or not changed, keeps it.
#[test]
fn a_grade_goes_with_the_steel() {
    let graded = |material| Preset {
        material,
        grade: Some(Grade::Mild),
        ..Preset::default()
    };
    let mut p = graded(Some(MaterialKind::Hardwood));
    no_grade_unless_steel(&mut p, Some(MaterialKind::Steel));
    assert_eq!(p.grade, None, "chosen away from steel");
    let mut p = graded(None);
    no_grade_unless_steel(&mut p, Some(MaterialKind::Steel));
    assert_eq!(p.grade, None, "reset");
    let mut p = graded(Some(MaterialKind::Steel));
    no_grade_unless_steel(&mut p, None);
    assert_eq!(p.grade, Some(Grade::Mild), "made a steel");
    let mut p = graded(Some(MaterialKind::Hardwood));
    no_grade_unless_steel(&mut p, Some(MaterialKind::Hardwood));
    assert_eq!(p.grade, Some(Grade::Mild), "not changed");
}

/// The rows that set one setting from another, clicked into and tabbed out of
/// without an edit: what they set is as it was.
#[cfg(feature = "ui-snapshots")]
mod tabbed_through {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    /// The surface speed and a preset's chip load of `tool`, in a form.
    fn speeds(tool: ToolSpec) -> Harness<'static, ToolSpec> {
        let mut h = Harness::new_ui_state(
            |ui, tool: &mut ToolSpec| {
                let mut d = Defaults::of(&*tool, &tool.clone());
                form(ui, "speeds", |ui| {
                    let mut rpm = Some(tool.rpm);
                    let m = Measure::Metric;
                    surface_speed_row(ui, (&mut d, "rpm"), &mut rpm, tool.diameter, m);
                    if let Some(r) = rpm {
                        tool.rpm = r;
                    }
                    let (flutes, rpm) = (tool.flutes, Some(tool.rpm));
                    if let Some(p) = tool.presets.first_mut() {
                        chip_load_row(ui, (&mut d, "feed"), &mut p.feed, rpm, flutes, m);
                    }
                });
                d.apply(tool);
            },
            tool,
        );
        h.run();
        h
    }

    fn tool() -> ToolSpec {
        ToolSpec {
            diameter: 6.35,
            flutes: Some(2),
            rpm: 18_000,
            presets: vec![Preset {
                name: "Roughing".into(),
                feed: Some(1000.0),
                ..Preset::default()
            }],
            ..ToolSpec::default()
        }
    }

    /// Click the `k`th number field and press Tab.
    fn tab_through(h: &mut Harness<'_, ToolSpec>, k: usize) {
        h.get_all_by_role(egui::accesskit::Role::SpinButton)
            .nth(k)
            .unwrap()
            .click();
        h.run();
        h.key_press(egui::Key::Tab);
        h.run();
    }

    /// The surface speed, shown to a tenth, does not set the spindle speed
    /// from that tenth when only tabbed through.
    #[test]
    #[ignore = "fails until stage 1 of the inputs rework: run with --features ui-snapshots -- --ignored"]
    fn the_surface_speed_tabbed_through_leaves_the_spindle_speed() {
        let mut h = speeds(tool());
        tab_through(&mut h, 0);
        assert_eq!(h.state().rpm, 18_000);
    }

    /// The chip load, shown to four places, does not set the feed from them
    /// when only tabbed through.
    #[test]
    #[ignore = "fails until stage 1 of the inputs rework: run with --features ui-snapshots -- --ignored"]
    fn the_chip_load_tabbed_through_leaves_the_feed() {
        let mut h = speeds(tool());
        tab_through(&mut h, 1);
        assert_eq!(h.state().presets[0].feed, Some(1000.0));
    }
}
