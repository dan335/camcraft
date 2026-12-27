//! The shape of a tool's cutting end, which every picture of a tool is made
//! from: the tool library's drawing, the help's figures and the 3D cutter.

use camcraft_core::job::{DRILL_POINT, ToolKind, ToolSpec};

/// Steps along a rounded corner.
const ARC_STEPS: u32 = 8;

/// The cutting end of `tool`, as (radius, z) points from the tip on the axis out
/// to where it reaches full width: a flat bottom and a quarter-round corner for
/// the end mills, a flat tip and a straight flank for a cone; a thread mill's
/// whole tooth, back in to its root. Both the side drawing and the 3D cutter
/// are made from it, on up from its last point.
pub fn tip_profile(tool: &ToolSpec) -> Vec<(f64, f64)> {
    let r = if tool.diameter.is_finite() && tool.diameter > 0.0 {
        tool.diameter / 2.0
    } else {
        0.5
    };
    let mut out = vec![(0.0, 0.0)];
    // A thread mill's tooth, whole: its lower flank from the root out to its
    // point, its upper flank back in to the root a pitch up, where its neck
    // goes on.
    if tool.kind == ToolKind::ThreadMill {
        let root = tool.thread_root_radius().clamp(0.0, r);
        let half = (tool.thread_profile() / 2.0).clamp(1.0, 89.0).to_radians();
        let rise = (r - root) * half.tan();
        if root > 0.0 {
            out.push((root, 0.0));
        }
        out.push((r, rise));
        out.push((root, 2.0 * rise));
        return out;
    }
    if matches!(tool.kind, ToolKind::Cone | ToolKind::Drill) {
        let (tip, angle) = match tool.kind {
            ToolKind::Drill => (0.0, tool.angle.unwrap_or(DRILL_POINT)),
            _ => (tool.tip_diameter / 2.0, tool.angle.unwrap_or(90.0)),
        };
        let tip = tip.clamp(0.0, r);
        let half = (angle / 2.0).clamp(1.0, 89.0).to_radians();
        if tip > 0.0 {
            out.push((tip, 0.0));
        }
        out.push((r, (r - tip) / half.tan()));
        return out;
    }
    let corner = match tool.kind {
        ToolKind::Ball => r,
        ToolKind::Bullnose => tool.corner.clamp(0.0, r),
        ToolKind::Flat | ToolKind::Cone | ToolKind::Drill | ToolKind::ThreadMill => 0.0,
    };
    if corner < r {
        out.push((r - corner, 0.0));
    }
    if corner > 0.0 {
        for i in 1..=ARC_STEPS {
            let t = std::f64::consts::FRAC_PI_2 * f64::from(i) / f64::from(ARC_STEPS);
            out.push((r - corner + corner * t.sin(), corner * (1.0 - t.cos())));
        }
    }
    out
}
