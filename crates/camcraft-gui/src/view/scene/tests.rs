use super::*;
use camcraft_core::job::ToolKind;

#[test]
fn a_move_takes_its_length_over_its_feed() {
    assert!((duration(100.0, Some(1000.0)) - 6.0).abs() < 1e-12);
    let rapid = duration(50.0, None);
    assert!((rapid - 50.0 / ASSUMED_RAPID * 60.0).abs() < 1e-12);
}

fn tool(kind: ToolKind, diameter: f64, corner: f64) -> ToolSpec {
    ToolSpec {
        kind,
        diameter,
        corner,
        ..ToolSpec::default()
    }
}

/// The cutter's tip is the controlled point: it must sit at the origin, and the
/// cutter must be as wide as the tool.
#[test]
fn cutters_have_their_tip_at_the_origin_and_their_real_width() {
    for t in [
        tool(ToolKind::Flat, 6.0, 0.0),
        tool(ToolKind::Ball, 6.0, 0.0),
        tool(ToolKind::Bullnose, 6.0, 1.0),
        ToolSpec {
            angle: Some(90.0),
            tip_diameter: 1.0,
            ..tool(ToolKind::Cone, 6.0, 0.0)
        },
        tool(ToolKind::Drill, 6.0, 0.0),
        ToolSpec {
            pitch: Some(1.0),
            flute_length: Some(1.0),
            ..tool(ToolKind::ThreadMill, 6.0, 0.0)
        },
    ] {
        let mesh = cutter_mesh(&t, None);
        let points = || mesh.iter().flatten();
        let lowest = points().map(|p| p.z).fold(f32::MAX, f32::min);
        assert!(lowest.abs() < 1e-6, "{:?}: tip at {lowest}", t.kind);
        let widest = points().map(|p| p.truncate().length()).fold(0.0, f32::max);
        assert!((widest - 3.0).abs() < 1e-4, "{:?}: radius {widest}", t.kind);
        // Only the very tip sits on the axis at Z=0 for a ball; a flat's whole
        // bottom face is at Z=0.
        let on_floor = points()
            .filter(|p| p.z.abs() < 1e-6)
            .map(|p| p.truncate().length());
        let floor = on_floor.fold(0.0, f32::max);
        match t.kind {
            ToolKind::Flat => assert!((floor - 3.0).abs() < 1e-4),
            ToolKind::Ball => assert!(floor < 1e-4),
            ToolKind::Bullnose => assert!((floor - 2.0).abs() < 1e-4),
            ToolKind::Cone => assert!((floor - 0.5).abs() < 1e-4, "{floor}"),
            ToolKind::Drill => assert!(floor < 1e-4, "{floor}"),
            // Its tooth's root, a pitch's V of 60° in from its point.
            ToolKind::ThreadMill => {
                let root = 3.0 - 0.5 / 30f32.to_radians().tan();
                assert!((floor - root).abs() < 1e-4, "{floor}");
            }
        }
    }
}
