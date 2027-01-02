//! The 3D view: the part, every operation's toolpath, the stock and the cutter,
//! drawn Z-up with orbit, pan and zoom.
//!
//! Rendered offscreen into its own colour and depth textures, with its own
//! multisampling, and shown in egui as an image. Drawing straight into egui's render
//! pass would need a depth buffer for the whole window, and would tie the pipelines
//! to however the window (or the headless snapshot renderer) happened to be
//! configured. Offscreen, the viewport owns everything it draws with.
//!
//! Toolpaths are instanced screen-space quads rather than GPU lines: a GPU line is
//! one physical pixel, half a point on a Retina display, and too thin to read.
//! Every segment is uploaded once per run, in machine order, so its instance index
//! *is* its order. Visibility by role and operation, and the playhead, are then a
//! uniform the vertex shader reads, not a buffer rebuilt on every change.
//!
//! What is picked, and what is under the pointer, is drawn over the part: its faces
//! again, in the accent, through a pipeline that passes where the part's own depth
//! is equal, so they lie exactly on it, over the faces an operation machines or
//! avoids, tinted so the same way; its edges as wide lines; its points as
//! marks painted over the picture. What the view hits is not decided here: the view
//! reports where the pointer is and whether it clicked, as a ray, and
//! the picker answers.

mod content;
mod gpu;
mod lines;
mod stock_gpu;
mod upload;

use camcraft_geom::heightmap::narrow;
use camcraft_geom::mesh::Aabb;
use eframe::egui;
use eframe::egui_wgpu::RenderState;
use glam::{DVec3, Mat4, Vec2, Vec3};

use crate::camera::{Camera, Projector};
use crate::stock::stock_ao;
use crate::viewcube::{self, Action};
use camcraft_ui::theme;
use gpu::Gpu;

pub use content::{
    Content, FaceTint, Highlight, Marker, NO_MODEL, Outline, OutlineKind, Plane, PointerEvent,
    StockChange, StockRef, StockShow, View,
};

/// Toolpath width, in points.
const LINE_WIDTH: f32 = 1.25;
/// How long the view takes to turn to where the view cube or home sends it, in
/// seconds: the design system's `--dur-slow`.
const TURN_SECONDS: f64 = 0.22;

/// How near the pointer must come to a layout's or a model's quiet cross,
/// in points, for it to say what it is.
const ZERO_REACH: f32 = 10.0;

fn v3(p: DVec3) -> [f32; 3] {
    [narrow(p.x), narrow(p.y), narrow(p.z)]
}

/// Each height plane's name and height, beside its corner furthest right on the
/// screen, where it is clearest of the part. Labels that would overlap are moved
/// apart, keeping their order down the screen.
fn plane_labels(ui: &egui::Ui, painter: &egui::Painter, projector: &Projector, planes: &[Plane]) {
    let font = theme::caption(ui.style());
    let mut labels: Vec<(egui::Pos2, &Plane)> = planes
        .iter()
        .filter_map(|p| {
            let at = p
                .corners()
                .into_iter()
                .filter_map(|c| projector.screen(c))
                .max_by(|a, b| a.x.total_cmp(&b.x))?;
            Some((at, p))
        })
        .collect();
    labels.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
    let rect = painter.clip_rect();
    let mut below = f32::NEG_INFINITY;
    for (at, plane) in labels {
        let galley = painter.layout_no_wrap(
            plane.label.clone(),
            font.clone(),
            theme::egui_color(plane.kind.color()),
        );
        let size = galley.size() + egui::vec2(12.0, 4.0);
        let x = (at.x + 8.0).min(rect.right() - size.x - 4.0);
        let y = (at.y - size.y / 2.0).max(below + 2.0);
        let bubble = egui::Rect::from_min_size(egui::pos2(x, y), size);
        below = bubble.bottom();
        painter.rect_filled(
            bubble,
            theme::RADIUS_SM,
            theme::egui_color(theme::surface_2()),
        );
        painter.galley(
            bubble.min + egui::vec2(6.0, 2.0),
            galley,
            egui::Color32::WHITE,
        );
    }
}

/// The viewport and everything it keeps between frames.
pub struct Viewport {
    camera: Camera,
    gpu: Option<Gpu>,
    /// The framing key the camera was last framed for.
    framed: Option<u64>,
    /// Fit what is shown again on the next frame that has it, from the angle
    /// it is seen at: it changed while something else was shown.
    fit_again: bool,
    /// The camera as last fitted, and the view's width over height then:
    /// while the camera is still so, untouched, it fits again when the
    /// view's shape changes.
    fitted: Option<(Camera, f32)>,
    /// A turn under way.
    turn: Option<Turn>,
    /// Where the view was last drawn.
    rect: Option<egui::Rect>,
}

/// The view turning from one camera to another, since a time in seconds.
#[derive(Debug, Clone, Copy)]
struct Turn {
    from: Camera,
    to: Camera,
    start: f64,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            camera: Camera::framing(Vec3::ZERO, Vec3::splat(30.0), 1.0),
            gpu: None,
            framed: None,
            fit_again: false,
            fitted: None,
            turn: None,
            rect: None,
        }
    }
}

impl Viewport {
    /// The camera as it stands, to keep while something else is shown.
    pub fn camera(&self) -> Camera {
        self.camera
    }

    /// Where the view was last drawn. Only the snapshot harness asks.
    #[cfg(any(test, feature = "testing"))]
    pub fn rect(&self) -> Option<egui::Rect> {
        self.rect
    }

    /// What takes a point to where the view last drew it on the screen. Only
    /// the snapshot harness asks.
    #[cfg(any(test, feature = "testing"))]
    pub fn projector(&self) -> Option<Projector> {
        let seen = self.camera.view_projection(self.aspect());
        Some(Projector::new(seen, self.rect?))
    }

    /// Look through `camera`, kept from before, or frame the next part shown under
    /// `framing` afresh when there is none. Kept, and what it shows has
    /// changed since it was (`changed`), it is fitted again from its angle.
    pub fn use_camera(&mut self, camera: Option<Camera>, framing: u64, changed: bool) {
        self.turn = None;
        self.fitted = None;
        self.fit_again = false;
        match camera {
            Some(c) => {
                self.camera = c;
                self.framed = Some(framing);
                self.fit_again = changed;
            }
            None => self.framed = None,
        }
    }

    /// Whether what is shown is to be fitted again on the next frame that
    /// has it. Only the tests ask.
    #[cfg(any(test, feature = "testing"))]
    pub fn fits_again(&self) -> bool {
        self.fit_again
    }

    /// Move the view by `by`, for when everything it shows has moved that much.
    pub fn shift(&mut self, by: DVec3) {
        self.camera.shift(Vec3::from(v3(by)));
    }

    /// Bring the view in on `point`, keeping the angle it is seen from.
    pub fn focus(&mut self, point: DVec3, radius: f32) {
        self.turn = None;
        let aspect = self.aspect();
        self.camera.focus(Vec3::from(v3(point)), radius, aspect);
    }

    /// The view's width over its height, where it was last drawn; square
    /// before it has been.
    fn aspect(&self) -> f32 {
        self.rect.map_or(1.0, |r| r.width() / r.height().max(1.0))
    }

    /// Where on the screen the view cube turns to `region`. Only the snapshot
    /// harness asks.
    #[cfg(any(test, feature = "testing"))]
    pub fn cube_point_for_snapshot(&self, region: glam::IVec3) -> Option<egui::Pos2> {
        viewcube::point_of(self.rect?, &self.camera, viewcube::Region(region))
    }

    /// Orbit the view as a drag of `dx`, `dy` points would. Only the snapshot
    /// harness asks.
    #[cfg(any(test, feature = "testing"))]
    pub fn orbit_for_snapshot(&mut self, dx: f32, dy: f32) {
        self.turn = None;
        self.camera.orbit(dx, dy);
    }

    /// Turn the view smoothly to `to`, from where it is.
    fn turn_to(&mut self, ui: &egui::Ui, to: Camera) {
        self.turn = Some(Turn {
            from: self.camera,
            to,
            start: ui.input(|i| i.time),
        });
        ui.ctx().request_repaint();
    }

    /// Carry a turn under way on to where it is by now, easing out, and keep
    /// frames coming until it arrives.
    fn keep_turning(&mut self, ui: &egui::Ui) {
        let Some(t) = self.turn else {
            return;
        };
        let now = ui.input(|i| i.time);
        // A share of a short turn, so it fits.
        #[allow(clippy::cast_possible_truncation)]
        let k = ((now - t.start) / TURN_SECONDS).clamp(0.0, 1.0) as f32;
        let eased = 1.0 - (1.0 - k).powi(3);
        self.camera = Camera::lerp(&t.from, &t.to, eased);
        if k >= 1.0 {
            self.turn = None;
        } else {
            ui.ctx().request_repaint();
        }
    }

    /// What the view cube asked for.
    fn act(&mut self, ui: &egui::Ui, action: Action) {
        match action {
            Action::Turn(dir) => {
                let to = self.turn.map_or(self.camera, |t| t.to).turned_to(dir);
                self.turn_to(ui, to);
            }
            Action::Orbit(d) => {
                self.turn = None;
                self.camera.orbit(d.x, d.y);
            }
            Action::Home => {
                let mut home = self.camera;
                home.reset(self.aspect());
                self.turn_to(ui, home);
            }
        }
    }

    /// Draw the viewport into the rest of `ui`, and say where the pointer is over
    /// it, if it is.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
        content: &Content<'_>,
    ) -> Option<PointerEvent> {
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        self.rect = Some(rect);
        self.handle_input(ui, &response, rect);
        self.keep_turning(ui);
        let aspect = self.aspect();
        let projector = Projector::new(self.camera.view_projection(aspect), rect);
        let event = response
            .hover_pos()
            .filter(|_| !response.dragged())
            .map(|pos| {
                let ndc: Vec2 = projector.ndc(pos);
                PointerEvent {
                    ray: self.camera.ray(aspect, ndc),
                    sight: self.camera.sight(),
                    pos,
                    clicked: response.clicked(),
                    projector,
                }
            });

        let Some(rs) = render_state else {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "3D view needs a GPU (wgpu), which is not available",
                theme::font(ui.style(), egui::TextStyle::Body),
                camcraft_ui::widgets::Level::Warn.color(),
            );
            return event;
        };
        let gpu = self.gpu.get_or_insert_with(|| Gpu::new(rs));
        gpu.upload(rs, content);

        // Fit what is shown, the part with its stock and the fixtures drawn,
        // whole in the view, wide or tall, each time it is framed afresh:
        // something newly shown from the first view's angle, the same thing
        // framed again (a place added) from the angle it is seen at. In
        // between the view is the person's, though it can always reach it all.
        let fixtures: Vec<Aabb> = content
            .fixtures
            .filter(|_| content.view.fixtures)
            .map(|(_, f)| f.iter().filter_map(|f| f.mesh.bounds()).collect())
            .unwrap_or_default();
        let shown = content
            .part_bounds
            .iter()
            .chain(&content.stock_box)
            .chain(&fixtures);
        if let Some(b) = Aabb::union_all(shown) {
            let centre = Vec3::from(v3(b.center()));
            let half = Vec3::from(v3(b.extent() * 0.5));
            let reach = half.length();
            if (self.framed != Some(content.framing) || self.fit_again) && content.part.is_some() {
                if self.framed.is_some() {
                    self.camera.fit(centre, half, aspect);
                } else {
                    self.camera = Camera::framing(centre, half, aspect);
                }
                self.framed = Some(content.framing);
                self.fit_again = false;
                self.camera.cover(reach);
                self.fitted = Some((self.camera, aspect));
            } else if let Some((camera, was)) = self.fitted
                && camera == self.camera
                && self.turn.is_none()
                && (was - aspect).abs() > 1e-3
            {
                // Not moved since it was fitted, and the view is another
                // shape now (the window resized, a panel widened): fit it
                // again.
                self.camera.fit_again(aspect);
                self.camera.cover(reach);
                self.fitted = Some((self.camera, aspect));
            }
            self.camera.cover(reach);
        }

        let ppp = ui.ctx().pixels_per_point();
        let px = [
            (rect.width() * ppp).round().max(1.0),
            (rect.height() * ppp).round().max(1.0),
        ];
        // Sizes in pixels are small, positive integers; the float came from egui.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let size = [px[0] as u32, px[1] as u32];
        let reach = content.part_bounds.map_or(stock_ao::reach_mm(0.0), |b| {
            let e = b.extent();
            stock_ao::reach_mm(e.x.max(e.y))
        });
        let frame = FrameInput {
            view_proj: self.camera.view_projection(aspect),
            projection: self.camera.projection(aspect),
            reach: narrow(reach),
            eye: self.camera.eye(),
            sight: self
                .camera
                .orthographic()
                .then(|| (self.camera.basis().0, self.camera.sight_length())),
            pixels: px,
            line_width: LINE_WIDTH * ppp,
            view: content.view,
            stock: content.stock.is_some(),
            fixture_lit: content.fixture_lit,
        };
        let Some(texture) = gpu.render(rs, size, &frame) else {
            return event;
        };
        ui.painter().image(
            texture,
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );

        paint_over(ui, (rect, response.hovered()), &projector, content);
        // A layout's or a model's quiet cross says what it is.
        if let (Some(said), Some(pos)) = (
            content.zero_said.filter(|_| content.view.origin),
            response.hover_pos(),
        ) && projector
            .screen(DVec3::ZERO)
            .is_some_and(|at| at.distance(pos) <= ZERO_REACH)
        {
            response.clone().on_hover_text_at_pointer(said);
        }
        // Over everything, and taking the pointer where it is drawn.
        if let Some(action) = viewcube::show(ui, rect, &self.camera) {
            self.act(ui, action);
        }
        event
    }

    fn handle_input(&mut self, ui: &egui::Ui, response: &egui::Response, rect: egui::Rect) {
        let shift = ui.input(|i| i.modifiers.shift);
        let d = response.drag_delta();
        // Pan with the middle or secondary button, or shift-drag: a trackpad has no
        // middle button. Orbit with a plain primary drag.
        // Moving the view by hand stops a turn under way.
        if response.dragged() {
            self.turn = None;
        }
        if response.dragged_by(egui::PointerButton::Middle)
            || response.dragged_by(egui::PointerButton::Secondary)
            || (shift && response.dragged_by(egui::PointerButton::Primary))
        {
            self.camera.pan(d.x, d.y, rect.height());
        } else if response.dragged_by(egui::PointerButton::Primary) {
            self.camera.orbit(d.x, d.y);
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.turn = None;
                self.camera.zoom(scroll);
            }
            let typing = ui.ctx().memory(|m| m.focused().is_some());
            if !typing && ui.input(|i| i.key_pressed(egui::Key::R)) {
                self.act(ui, Action::Home);
            }
        }
    }
}

/// What is painted over the picture: the height planes' labels, picked points and
/// the one under the pointer, the hint, and what the view says when it is empty.
fn paint_over(
    ui: &egui::Ui,
    (rect, hovered): (egui::Rect, bool),
    projector: &Projector,
    content: &Content<'_>,
) {
    let painter = ui.painter_at(rect);
    plane_labels(ui, &painter, projector, content.planes);

    // Picked points, then the one under the pointer, over the picture.
    let edge = egui::Stroke::new(1.5, theme::egui_color(theme::bg()));
    for at in content.selection.iter().flat_map(|(_, h)| &h.markers) {
        if let Some(p) = projector.screen(*at) {
            painter.circle(p, 5.0, theme::egui_color(theme::SELECTED), edge);
        }
    }
    for at in content.hover.iter().flat_map(|(_, h)| &h.markers) {
        if let Some(p) = projector.screen(*at) {
            let ring = egui::Stroke::new(2.0, theme::egui_color(theme::HOVER));
            painter.circle_stroke(p, 7.0, ring);
            painter.circle_filled(p, 2.5, theme::egui_color(theme::HOVER));
        }
    }
    marks(ui, &painter, projector, (&content.marks, hovered));
    if let Some(hint) = content.hint {
        // In the accent, as a primary button is: dark text on amber.
        let text = theme::egui_color(theme::bg());
        let galley = painter.layout_no_wrap(
            hint.to_string(),
            theme::font(ui.style(), egui::TextStyle::Body),
            text,
        );
        // Low in the view, clear of the card describing what was picked, which
        // sits at the top.
        let at = rect.center_bottom() - egui::vec2(0.0, 44.0);
        let bubble = egui::Rect::from_center_size(
            at - egui::vec2(0.0, galley.size().y / 2.0),
            galley.size() + egui::vec2(20.0, 10.0),
        );
        painter.rect_filled(bubble, theme::RADIUS_SM, theme::egui_color(theme::accent()));
        painter.galley(bubble.center() - galley.size() / 2.0, galley, text);
    }

    let faint = theme::egui_color(theme::text_3());
    if content.part.is_none() {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            content.empty,
            theme::font(ui.style(), egui::TextStyle::Heading),
            faint,
        );
    }
    ui.painter().text(
        rect.left_bottom() + egui::vec2(12.0, -10.0),
        egui::Align2::LEFT_BOTTOM,
        "drag to orbit · shift-drag or right-drag to pan · scroll to zoom · the cube turns · R resets",
        theme::caption(ui.style()),
        faint,
    );
}

/// Places marked on the path, each a diamond edged in the background, so it
/// reads over the paths and the material alike; the one under the pointer
/// says what it is, and the pointer says it can be clicked.
fn marks(
    ui: &egui::Ui,
    painter: &egui::Painter,
    projector: &Projector,
    (marks, hovered): (&[Marker], bool),
) {
    let edge = egui::Stroke::new(1.5, theme::egui_color(theme::bg()));
    let r = 5.5;
    for m in marks {
        let Some(p) = projector.screen(m.at) else {
            continue;
        };
        let diamond = vec![
            p + egui::vec2(0.0, -r),
            p + egui::vec2(r, 0.0),
            p + egui::vec2(0.0, r),
            p + egui::vec2(-r, 0.0),
        ];
        painter.add(egui::Shape::convex_polygon(
            diamond,
            theme::egui_color(m.color),
            edge,
        ));
    }
    // Only where the pointer is over the view itself, not over what is drawn
    // above it, as the block under the playhead is: a click there is not
    // the view's.
    let Some(pos) = ui
        .ctx()
        .pointer_hover_pos()
        .filter(|p| hovered && painter.clip_rect().contains(*p))
    else {
        return;
    };
    let Some(m) = Marker::under(marks, projector, pos) else {
        return;
    };
    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    let font = theme::font(ui.style(), egui::TextStyle::Small);
    let wrap = 320.0;
    let galley = painter.layout(
        m.text.clone(),
        font,
        theme::egui_color(theme::text_1()),
        wrap,
    );
    let size = galley.size() + egui::vec2(2.0 * theme::SPACE_3, 2.0 * theme::SPACE_2);
    let rect = painter.clip_rect();
    let at = egui::pos2(
        (pos.x + theme::SPACE_4).min(rect.right() - size.x - theme::SPACE_2),
        (pos.y - size.y - theme::SPACE_3).max(rect.top() + theme::SPACE_2),
    );
    let bubble = egui::Rect::from_min_size(at, size);
    painter.rect(
        bubble,
        theme::RADIUS_SM,
        theme::egui_color(theme::surface_2()),
        egui::Stroke::new(1.0, theme::egui_color(theme::border())),
        egui::StrokeKind::Inside,
    );
    painter.galley(
        bubble.min + egui::vec2(theme::SPACE_3, theme::SPACE_2),
        galley,
        theme::egui_color(theme::text_1()),
    );
}

struct FrameInput {
    view_proj: Mat4,
    /// The projection alone, for the part's occlusion.
    projection: Mat4,
    /// How far, in millimetres, the part's occlusion reaches.
    reach: f32,
    eye: Vec3,
    /// Looking orthographically, which way, and how far back a line of sight
    /// starts from what it shows.
    sight: Option<(Vec3, f32)>,
    pixels: [f32; 2],
    line_width: f32,
    view: View,
    /// Whether there is material to draw this frame.
    stock: bool,
    /// The fixture the panel lights, by its place among them.
    fixture_lit: Option<usize>,
}
