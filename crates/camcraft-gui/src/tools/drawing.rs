//! A tool drawn side on, to scale: cutter, shank and holder.
//!
//! The drawing is pure geometry in millimetres, with the tip at the origin and +Z
//! up the tool, so the proportions can be tested without a screen; [`paint_tool`]
//! puts it on one. Dimensions the tool does not give are assumed from its diameter
//! and marked as assumed, so the picture never claims more than the tool says.

use camcraft_job::{Machine, ToolKind, ToolSpec};
use camcraft_toolpath::cutter::assembly::Assembly;
use eframe::egui;

use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::tool_profile::tip_profile;
use camcraft_ui::widgets;

/// What a region of the drawing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The cutting length.
    Flutes,
    /// The body between the flutes and the shank: shoulder and shank together.
    Shank,
    /// The holder, above its face.
    Holder,
}

/// One closed outline, as (radius, z) points, drawn mirrored about the axis.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    /// Which part it is.
    pub part: Part,
    /// The right-hand half of the outline, from bottom to top; the drawing mirrors it.
    pub half: Vec<(f64, f64)>,
}

/// The whole drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    /// Outlines, from the tip up.
    pub outlines: Vec<Outline>,
    /// Height of the holder's face above the tip: the stickout.
    pub holder_face: f64,
    /// The widest anything is, in radius.
    pub max_radius: f64,
    /// The top of the drawing.
    pub height: f64,
    /// Names of the dimensions that were assumed rather than given.
    pub assumed: Vec<&'static str>,
}

/// Draw `tool`, the whole of it as it is held: its cutting end, its neck and
/// shank, and its holder, or where it has none `machine`'s nose (on a tool
/// changer, the spindle above its holder), as the
/// run checks them ([`Assembly`]).
pub fn draw(tool: &ToolSpec, machine: Option<&Machine>) -> Drawing {
    let d = if tool.diameter.is_finite() && tool.diameter > 0.0 {
        tool.diameter
    } else {
        1.0
    };
    let r = d / 2.0;
    let assembly = Assembly::of(tool, machine);
    let mut assumed = assembly.assumed.clone();
    let stickout = assembly.stickout;
    let overall = match tool.overall_length.filter(|l| l.is_finite() && *l > 0.0) {
        Some(l) => l,
        None => {
            assumed.push("overall length");
            stickout + 2.0 * d
        }
    };

    // The cutting end, then the side up to the end of the flutes; a long V-bit's
    // flank can outrun them.
    let mut cutter = tip_profile(tool);
    let (edge, end) = cutter.last().copied().unwrap_or((r, 0.0));
    let flutes = assembly.flutes.max(end);
    cutter.push((edge, flutes));
    cutter.push((0.0, flutes));
    let mut outlines = vec![Outline {
        part: Part::Flutes,
        half: cutter,
    }];
    let mut max_radius = r;
    let mut top = overall;
    // Its shank runs on into the holder, hidden there, to its end.
    let shank_r = tool.shank_diameter() / 2.0;
    outlines.push(Outline {
        part: Part::Shank,
        half: vec![
            (0.0, stickout),
            (shank_r, stickout),
            (shank_r, overall),
            (0.0, overall),
        ],
    });
    for piece in &assembly.pieces {
        let part = if piece.kind.is_shank() {
            Part::Shank
        } else {
            Part::Holder
        };
        let bottom = piece.bottom.max(flutes.min(piece.top));
        outlines.push(Outline {
            part,
            half: vec![
                (0.0, bottom),
                (piece.lower_radius, bottom),
                (piece.upper_radius, piece.top),
                (0.0, piece.top),
            ],
        });
        max_radius = max_radius.max(piece.lower_radius).max(piece.upper_radius);
        top = top.max(piece.top);
    }
    Drawing {
        outlines,
        holder_face: stickout,
        max_radius,
        height: top,
        assumed,
    }
}

/// A tool type's name, as the user reads it.
pub fn kind_name(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::Flat => "flat",
        ToolKind::Ball => "ball",
        ToolKind::Bullnose => "bullnose",
        ToolKind::Cone => "V-bit / chamfer",
        ToolKind::Drill => "drill",
        ToolKind::ThreadMill => "thread mill",
    }
}

/// The cutting end of `tool` and the start of its shank, small, in `rect`: what
/// tells a ball from a V-bit in a list. Wide cutters are drawn wider, though
/// not to scale, so that a thin one is still seen. Greyed where `faint`.
pub fn paint_shape(painter: &egui::Painter, rect: egui::Rect, tool: &ToolSpec, faint: bool) {
    let tip = tip_profile(tool);
    let r = tip.iter().map(|p| p.0).fold(0.0, f64::max).max(1e-6);
    let (root, tip_top) = tip.last().copied().unwrap_or((r, 0.0));
    // From 1 mm across to 25 mm and over, in a step for each doubling.
    let share = (tool.diameter.clamp(1.0, 25.0).log2() / 25.0_f64.log2()).clamp(0.0, 1.0);
    let half = f64::from(rect.width()) * (0.08 + 0.27 * share);
    // A long point is drawn narrower, to leave room for what is above it.
    let room = f64::from(rect.height());
    let scale = (half / r).min(0.6 * room / tip_top.max(1e-6));
    let flutes = (tip_top * scale).max(0.55 * room);
    let shank = (tool.shank_diameter() / 2.0 * scale).clamp(1.5, f64::from(rect.width()) / 2.0);
    let base = rect.center_bottom();
    // A few points across.
    #[allow(clippy::cast_possible_truncation)]
    let at = |x: f64, z: f64| base + egui::vec2(x as f32, -z as f32);
    let (cutter, held) = if faint {
        (theme::text_4(), theme::border_strong())
    } else {
        (theme::accent(), theme::text_3())
    };
    let block = |half: f64, bottom: f64, top: f64, color| {
        let block = egui::Rect::from_two_pos(at(-half, bottom), at(half, top));
        painter.rect_filled(block, 0.0, theme::egui_color(color));
    };
    block(shank, flutes, room, held);
    // Above a thread mill's tooth is its neck, and above any other end its
    // flutes.
    let neck = if tool.kind == ToolKind::ThreadMill {
        held
    } else {
        cutter
    };
    block(root * scale, tip_top * scale, flutes, neck);
    if tip_top > 0.0 {
        let side = |s: f64| move |p: &(f64, f64)| at(s * p.0 * scale, p.1 * scale);
        let mut points: Vec<egui::Pos2> = tip.iter().map(side(1.0)).collect();
        points.extend(tip.iter().rev().map(side(-1.0)));
        painter.add(egui::Shape::convex_polygon(
            points,
            theme::egui_color(cutter),
            egui::Stroke::NONE,
        ));
    }
}

/// The height of a tool's picture.
const PICTURE: f32 = 180.0;

/// The tool, side on and to scale, held in its holder or `machine`'s nose
/// ([`draw`]), with the face it comes out of marked, on the CAD grid.
pub fn paint_tool(ui: &mut egui::Ui, tool: &ToolSpec, machine: Option<&Machine>, m: Measure) {
    let d = draw(tool, machine);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), PICTURE),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, theme::RADIUS_SM, theme::egui_color(theme::bg()));
    widgets::grid_background(&painter, rect);
    painter.rect_stroke(
        rect,
        theme::RADIUS_SM,
        egui::Stroke::new(1.0, theme::egui_color(theme::border())),
        egui::StrokeKind::Inside,
    );
    let margin = 16.0_f64;
    let w = f64::from(rect.width()) - 2.0 * margin;
    let h = f64::from(rect.height()) - 2.0 * margin;
    let scale = (w / (2.0 * d.max_radius.max(1e-6))).min(h / d.height.max(1e-6));
    let base = rect.center_bottom() - egui::vec2(0.0, 16.0);
    // Drawing coordinates are millimetres at most a few hundred across.
    #[allow(clippy::cast_possible_truncation)]
    let at = |x: f64, z: f64| base + egui::vec2((x * scale) as f32, -(z * scale) as f32);
    for o in &d.outlines {
        let (fill, stroke) = match o.part {
            Part::Flutes => (theme::accent(), theme::accent_hover()),
            Part::Shank => (theme::text_3(), theme::text_2()),
            Part::Holder => (theme::border_strong(), theme::text_3()),
        };
        // Right half up, left half down: one closed, convex outline per part.
        let mut points: Vec<egui::Pos2> = o.half.iter().map(|(x, z)| at(*x, *z)).collect();
        points.extend(o.half.iter().rev().map(|(x, z)| at(-x, *z)));
        painter.add(egui::Shape::convex_polygon(
            points,
            theme::egui_color(fill),
            egui::Stroke::new(1.0, theme::egui_color(stroke)),
        ));
    }
    // The holder face: where the stickout is measured to.
    let face = at(0.0, d.holder_face).y;
    painter.line_segment(
        [
            egui::pos2(rect.left() + 8.0, face),
            egui::pos2(rect.right() - 8.0, face),
        ],
        egui::Stroke::new(1.0, theme::egui_color(theme::text_3())),
    );
    // Just below the face line, at the right edge: above it the holder is at its
    // widest, and below it only the narrower cutter, centred. Anywhere nearer the
    // middle, dim text lands on the grey shank and disappears. Where a tall
    // holder and spindle bring the face down onto the diameter's line at the
    // bottom, it goes just above the face line instead.
    let caption = theme::caption(ui.style());
    let line = caption.size + 2.0;
    let (at_face, align) = if face + 4.0 + line > rect.bottom() - 6.0 - line {
        (face - 4.0, egui::Align2::RIGHT_BOTTOM)
    } else {
        (face + 4.0, egui::Align2::RIGHT_TOP)
    };
    painter.text(
        egui::pos2(rect.right() - 10.0, at_face),
        align,
        format!("stickout {}", m.length(d.holder_face, 1)),
        caption,
        theme::egui_color(theme::text_3()),
    );
    painter.text(
        egui::pos2(rect.right() - 10.0, rect.bottom() - 6.0),
        egui::Align2::RIGHT_BOTTOM,
        format!("Ø {}", m.length(tool.diameter, 2)),
        theme::caption(ui.style()),
        ui.visuals().text_color(),
    );
    if !d.assumed.is_empty() {
        ui.label(
            egui::RichText::new(format!(
                "Not set, so the drawing guesses them: {}.",
                d.assumed.join(", ")
            ))
            .size(theme::TEXT_SM)
            .color(theme::egui_color(theme::text_4())),
        );
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use camcraft_job::{Holder, HolderSegment};

    fn widest(d: &Drawing, part: Part) -> f64 {
        d.outlines
            .iter()
            .filter(|o| o.part == part)
            .flat_map(|o| o.half.iter().map(|p| p.0))
            .fold(0.0, f64::max)
    }

    /// Drawn to scale: the cutter is as wide as the tool, the tip is at zero, and
    /// the holder starts exactly at the stickout.
    #[test]
    fn a_tool_is_drawn_to_its_own_dimensions() {
        let tool = ToolSpec {
            kind: ToolKind::Ball,
            diameter: 6.0,
            flute_length: Some(12.0),
            stickout: Some(25.0),
            shank_diameter: Some(6.0),
            overall_length: Some(50.0),
            holder: Some(Holder {
                name: "ER20".into(),
                segments: vec![HolderSegment::cylinder(32.0, 20.0)],
            }),
            ..ToolSpec::default()
        };
        let d = draw(&tool, None);
        assert!((widest(&d, Part::Flutes) - 3.0).abs() < 1e-9);
        assert_eq!(d.holder_face, 25.0);
        let holder_bottom = d
            .outlines
            .iter()
            .filter(|o| o.part == Part::Holder)
            .flat_map(|o| o.half.iter().map(|p| p.1))
            .fold(f64::MAX, f64::min);
        assert_eq!(holder_bottom, 25.0);
        assert_eq!(widest(&d, Part::Holder), 16.0);
        let lowest = d
            .outlines
            .iter()
            .flat_map(|o| o.half.iter().map(|p| p.1))
            .fold(f64::MAX, f64::min);
        assert_eq!(lowest, 0.0, "the tip is at the origin");
        assert!(d.assumed.is_empty());
        assert_eq!(d.height, 50.0_f64.max(45.0));
    }

    /// What the tool does not say is assumed, and named as assumed.
    #[test]
    fn missing_dimensions_are_assumed_out_loud() {
        let d = draw(&ToolSpec::default(), None);
        assert!(d.assumed.contains(&"stickout"));
        assert!(d.assumed.contains(&"flute length"));
        assert!((widest(&d, Part::Flutes) - 3.0).abs() < 1e-9);
    }

    /// A thread mill is drawn as its tooth on its neck: widest at the tooth's
    /// point, half a pitch up, and in to its root below and above it, where
    /// its neck goes on up to the shoulder, as narrow, then its shank.
    #[test]
    fn a_thread_mill_is_a_tooth_on_a_neck() {
        let tool = ToolSpec {
            kind: ToolKind::ThreadMill,
            diameter: 9.14,
            pitch: Some(1.75),
            flute_length: Some(1.75),
            shoulder_length: Some(22.0),
            shank_diameter: Some(9.525),
            stickout: Some(30.0),
            ..ToolSpec::default()
        };
        let root = tool.thread_root_radius();
        let d = draw(&tool, None);
        let tooth = &d.outlines[0].half;
        assert!(tooth.contains(&(root, 0.0)), "{tooth:?}");
        let point = tooth.iter().find(|p| p.0 == 4.57).unwrap();
        assert!((point.1 - 0.875).abs() < 1e-9, "{tooth:?}");
        assert!((tooth.last().unwrap().1 - 1.75).abs() < 1e-9);
        let neck = &d.outlines[2].half;
        assert!(neck.iter().all(|p| p.0 <= root + 1e-12), "{neck:?}");
        assert!((widest(&d, Part::Shank) - 9.525 / 2.0).abs() < 1e-9);
        assert_eq!(kind_name(tool.kind), "thread mill");
    }

    #[test]
    fn a_flat_is_square_and_a_ball_is_round() {
        let flat = draw(&ToolSpec::default(), None);
        let flutes = &flat.outlines[0].half;
        assert!(flutes.contains(&(3.0, 0.0)), "square corner at the tip");
        let ball = draw(
            &ToolSpec {
                kind: ToolKind::Ball,
                ..ToolSpec::default()
            },
            None,
        );
        assert!(
            !ball.outlines[0]
                .half
                .iter()
                .any(|p| p.1 == 0.0 && p.0 > 0.0)
        );
    }

    /// A tool with no holder of its own is drawn in the spindle's nose, from
    /// its stickout up, as a machine's picture shows it; on a collet spindle
    /// a holder of its own is drawn in its place, and on a tool changer the
    /// spindle is drawn on top of it.
    #[test]
    fn a_tool_is_drawn_in_what_holds_it() {
        let router = Machine {
            nose: vec![
                HolderSegment::cylinder(35.0, 19.5),
                HolderSegment::cylinder(80.0, 160.0),
            ],
            ..Machine::default()
        };
        let tool = ToolSpec {
            stickout: Some(25.0),
            ..ToolSpec::default()
        };
        assert_eq!(widest(&draw(&tool, None), Part::Holder), 0.0);
        let held = draw(&tool, Some(&router));
        assert_eq!(widest(&held, Part::Holder), 40.0);
        assert_eq!(held.holder_face, 25.0);
        assert_eq!(held.height, 25.0 + 19.5 + 160.0);
        let own = ToolSpec {
            holder: Some(Holder {
                name: "ER20".into(),
                segments: vec![HolderSegment::cylinder(32.0, 20.0)],
            }),
            ..tool
        };
        assert_eq!(widest(&draw(&own, Some(&router)), Part::Holder), 16.0);
        let changer = Machine {
            holders: true,
            ..router
        };
        let in_holder = draw(&own, Some(&changer));
        assert_eq!(widest(&in_holder, Part::Holder), 40.0);
        assert_eq!(in_holder.height, 25.0 + 20.0 + 19.5 + 160.0);
    }
}
