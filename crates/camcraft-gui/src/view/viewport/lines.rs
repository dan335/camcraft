//! The viewport's lines: every move of the run, and every line that is not a
//! move, as instanced quads; and the one table of the kinds they are drawn as,
//! which the shaders' constants are made from.

use eframe::wgpu;

use super::content::{Outline, OutlineKind, View};
use super::gpu::{PipelineSpec, linear_rgba, pipeline, source};
use super::v3;
use crate::view::roles::{self, ROLES};
use crate::view::scene::Scene;
use crate::view::shading::{self, MEASURES, SHADES};
use camcraft_ui::plane::PlaneKind;
use camcraft_ui::theme;

pub(super) const LINE_SHADER: &str = include_str!("shaders/line.wgsl");

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct LineInstance {
    pub(super) a: [f32; 3],
    pub(super) b: [f32; 3],
    pub(super) kind: u32,
    pub(super) op: u32,
    /// A move's class under each measure the path can be coloured by
    /// ([`shading::packed`]); nothing for a line that is not a move.
    pub(super) shade: u32,
}

/// When a kind of line that is not a move is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShownWith {
    /// With the stock's outline, as ticked under Show.
    Stock,
    /// With the work zero's axes, likewise.
    Origin,
    /// With the fixtures, likewise.
    Fixtures,
    /// With the tabs, likewise.
    Tabs,
    /// Always, whenever there is one to draw.
    Always,
}

/// How many times a path's width picks and the boundary are drawn, to read
/// over the part.
const WIDE: f32 = 2.0;
/// How many times a path's width the work zero's axes are drawn: a line as
/// thin as a path's is lost among the paths and the stock's edges.
const AXIS: f32 = 3.0;
/// How many times a path's width the square at the work zero is across.
const ZERO: f32 = 8.0;
/// How many times a path's width wider than a part of the zero's mark the
/// line under it is: a path's width of the view's ground either side of it.
const UNDER: f32 = 2.0;

/// A kind of line that is not a move: what it shows, its colour, how many
/// times a path's width it is drawn, whether it is only a hint and drawn
/// faint ([`theme::faint`]), whether it lies on a face of the block, and when
/// it is shown.
struct LineKind {
    outline: OutlineKind,
    color: [u8; 3],
    width: f32,
    faint: bool,
    /// On a face of the block, as the grain is on its underside: pulled
    /// towards the eye only far enough to win over that face, so that what
    /// stands a little above it, as a part's floor, hides it.
    on_face: bool,
    /// Drawn the colour of the view's ground in the palette now, whatever its
    /// colour: what lies under a part of the work zero's mark.
    ground: bool,
    shown: ShownWith,
}

impl LineKind {
    /// Its colour as drawn in the palette now.
    fn drawn(&self) -> [u8; 3] {
        if self.ground {
            theme::bg()
        } else if self.faint {
            theme::faint(self.color)
        } else {
            self.color
        }
    }
}

/// A kind of line drawn thin, shown always.
const fn thin(outline: OutlineKind, color: [u8; 3]) -> LineKind {
    LineKind {
        outline,
        color,
        width: 1.0,
        faint: false,
        on_face: false,
        ground: false,
        shown: ShownWith::Always,
    }
}

/// A kind of line drawn wide, shown always: picks and the boundary as chosen.
const fn wide(outline: OutlineKind, color: [u8; 3]) -> LineKind {
    LineKind {
        width: WIDE,
        ..thin(outline, color)
    }
}

/// A part of the work zero's mark, `width` times a path's width, shown as
/// ticked under Show.
const fn zero_mark(outline: OutlineKind, color: [u8; 3], width: f32) -> LineKind {
    LineKind {
        width,
        ..ticked(outline, color, ShownWith::Origin)
    }
}

/// What lies under a part of the work zero's mark `width` times a path's
/// width: the view's ground, a path's width wider either side.
const fn zero_under(outline: OutlineKind, width: f32) -> LineKind {
    LineKind {
        ground: true,
        ..zero_mark(outline, theme::MATERIAL, width + UNDER)
    }
}

/// A kind of line shown as ticked under Show.
const fn ticked(outline: OutlineKind, color: [u8; 3], shown: ShownWith) -> LineKind {
    LineKind {
        shown,
        ..thin(outline, color)
    }
}

/// Every kind of line that is not a move. The kind the shader knows one by is
/// its place here, after the move roles ([`ROLES`]).
const LINE_KINDS: [LineKind; 23] = [
    ticked(OutlineKind::Stock, theme::MATERIAL, ShownWith::Stock),
    // The grain on the stock's underside: the outline's colour, faint, a hint
    // about the block rather than its geometry, and on that face.
    LineKind {
        on_face: true,
        ..hint(OutlineKind::Grain, theme::MATERIAL, ShownWith::Stock)
    },
    zero_mark(OutlineKind::AxisX, theme::AXIS_X, AXIS),
    zero_mark(OutlineKind::AxisY, theme::AXIS_Y, AXIS),
    zero_mark(OutlineKind::AxisZ, theme::AXIS_Z, AXIS),
    // The work zero itself, a square where the three axes meet.
    zero_mark(OutlineKind::Zero, theme::GRAY_8, ZERO),
    zero_under(OutlineKind::AxisUnder, AXIS),
    zero_under(OutlineKind::ZeroUnder, ZERO),
    // A layout's or a model's own zero: thin, in the grey of quiet words.
    ticked(OutlineKind::Origin, theme::GRAY_8, ShownWith::Origin),
    wide(OutlineKind::Selected, theme::SELECTED),
    wide(OutlineKind::Hover, theme::HOVER),
    wide(OutlineKind::Boundary, theme::BOUNDARY),
    // Where the tool's centre may go against the boundary, and the hatching over
    // what it cuts outside the part.
    thin(OutlineKind::Limit, theme::BOUNDARY_LIMIT),
    thin(OutlineKind::Channel, theme::CHANNEL),
    // The layout's tabs: stock left standing, so drawn with the stock in its
    // colour, but wide, as they stand inside the block among the part's
    // edges and would be lost in its thin lines.
    LineKind {
        width: WIDE,
        ..ticked(OutlineKind::Tab, theme::MATERIAL, ShownWith::Tabs)
    },
    // How near a fixture any move may come, with the fixtures.
    ticked(OutlineKind::Fixture, theme::FIXTURE, ShownWith::Fixtures),
    // The dowel pins and the line the block turns about, with the fixtures
    // that hold it, in their colour: wide, as they stand among the part's
    // edges.
    LineKind {
        width: WIDE,
        ..ticked(OutlineKind::Pin, theme::FIXTURE, ShownWith::Fixtures)
    },
    // Only uploaded while a stock is being picked.
    thin(OutlineKind::Ghost, theme::GHOST),
    // Only uploaded while a setup is being generated.
    thin(OutlineKind::Preview, theme::PATH_PREVIEW),
    plane(PlaneKind::Clearance),
    plane(PlaneKind::Retract),
    plane(PlaneKind::Top),
    plane(PlaneKind::Bottom),
];

/// A kind of line shown as ticked, only a hint: drawn faint.
const fn hint(outline: OutlineKind, color: [u8; 3], shown: ShownWith) -> LineKind {
    LineKind {
        faint: true,
        ..ticked(outline, color, shown)
    }
}

/// The edges of one of an operation's height planes, in its colour.
const fn plane(kind: PlaneKind) -> LineKind {
    thin(OutlineKind::Plane(kind), kind.color())
}

/// Kinds of line that are moves: one a role.
const MOVE_KINDS: usize = ROLES.len();

/// Kinds of line in all, and so colours.
pub(super) const KINDS: usize = MOVE_KINDS + LINE_KINDS.len();

// Each has a bit of the shader's 32-bit masks.
const _: () = assert!(KINDS <= 32);

/// Each kind of line that is not a move with its kind, as the shader knows it.
fn numbered() -> impl Iterator<Item = (u32, &'static LineKind)> {
    (0u32..).skip(MOVE_KINDS).zip(&LINE_KINDS)
}

/// The kind the shader draws `outline` as.
pub(super) fn kind_of(outline: OutlineKind) -> u32 {
    numbered()
        .find(|(_, k)| k.outline == outline)
        .map_or(0, |(i, _)| i)
}

/// Each kind's colour, in linear light, as drawn in the palette now: the move
/// roles', then the rest's.
pub(super) fn kind_colors() -> [[f32; 4]; KINDS] {
    let mut out = [[0.0; 4]; KINDS];
    let roles = ROLES.map(roles::role_srgb);
    let colors = roles
        .into_iter()
        .chain(LINE_KINDS.iter().map(LineKind::drawn));
    for (slot, c) in out.iter_mut().zip(colors) {
        *slot = linear_rgba(c, 1.0);
    }
    out
}

/// A colour for each class of each measure the path can be coloured by
/// ([`shading`]), measure after measure.
pub(super) const SHADE_SLOTS: usize = MEASURES.len() * SHADES;

// Each has a bit of the shader's mask of what is drawn wide.
const _: () = assert!(SHADE_SLOTS <= 32);

/// Each class's colour, in linear light, in the palette now: measure after
/// measure, [`SHADES`] each.
pub(super) fn shade_colors() -> [[f32; 4]; SHADE_SLOTS] {
    let mut out = [[0.0; 4]; SHADE_SLOTS];
    for (m, by) in MEASURES.iter().enumerate() {
        for shade in 0..SHADES {
            let c = by.shade_srgb(u8::try_from(shade).unwrap_or(0));
            if let Some(slot) = out.get_mut(m * SHADES + shade) {
                *slot = linear_rgba(c, 1.0);
            }
        }
    }
    out
}

/// A bit for each class drawn wide, measure after measure.
fn wide_shades() -> u32 {
    let mut mask = 0u32;
    for (m, by) in MEASURES.iter().enumerate() {
        for shade in 0..SHADES {
            if by.wide(u8::try_from(shade).unwrap_or(0)) {
                mask |= 1 << (m * SHADES + shade);
            }
        }
    }
    mask
}

/// A bit for each kind of line `view` shows: the move roles it shows, the
/// stock's outline, the work zero's axes, the fixtures' clearances and the
/// tabs as ticked, and the rest always.
pub(super) fn kinds_shown(view: &View) -> u32 {
    let roles = view.roles & ((1 << MOVE_KINDS) - 1);
    numbered().fold(roles, |mask, (i, k)| {
        let on = match k.shown {
            ShownWith::Stock => view.stock,
            ShownWith::Origin => view.origin,
            ShownWith::Fixtures => view.fixtures,
            ShownWith::Tabs => view.tabs,
            ShownWith::Always => true,
        };
        if on { mask | (1 << i) } else { mask }
    })
}

/// The operation `view` shows alone, as the shader takes it: one more than its
/// index, and zero for none.
pub(super) fn only_op(view: &View) -> u32 {
    view.only.map_or(0, |i| {
        u32::try_from(i)
            .ok()
            .and_then(|i| i.checked_add(1))
            .unwrap_or(u32::MAX)
    })
}

/// How many times a path's width each kind of line is drawn, as the shader
/// writes them: a move once, then the rest's.
fn kind_widths() -> String {
    std::iter::repeat_n(1.0_f32, MOVE_KINDS)
        .chain(LINE_KINDS.iter().map(|k| k.width))
        .map(|w| format!("{w:?}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The shaders' constants for the kinds of line: how many there are, how many of
/// them are moves, how wide each is drawn, which lie on a face of the block
/// and which under a part of the work zero's mark, a bit each, and how wide a
/// move of a class to look at first is drawn.
pub(super) fn wgsl_constants() -> String {
    let on_face = numbered()
        .filter(|(_, k)| k.on_face)
        .fold(0u32, |mask, (i, _)| mask | (1 << i));
    let under = numbered()
        .filter(|(_, k)| k.ground)
        .fold(0u32, |mask, (i, _)| mask | (1 << i));
    format!(
        "const LINE_KINDS: u32 = {KINDS}u;\n\
         const MOVE_KINDS: u32 = {MOVE_KINDS}u;\n\
         const ON_FACE_KINDS: u32 = {on_face}u;\n\
         const UNDER_KINDS: u32 = {under}u;\n\
         const SHADES: u32 = {SHADES}u;\n\
         const SHADE_SLOTS: u32 = {SHADE_SLOTS}u;\n\
         const WIDE_SHADES: u32 = {}u;\n\
         const WIDE: f32 = {WIDE:?};\n\
         fn kind_width(kind: u32) -> f32 {{\n\
         \x20   var widths = array<f32, {KINDS}>({});\n\
         \x20   return widths[min(kind, LINE_KINDS - 1u)];\n\
         }}\n",
        wide_shades(),
        kind_widths()
    )
}

/// The scene's moves as lines, in machine order, an arc as several; and how many
/// lines the moves up to and including each one make, so the playhead, which
/// counts moves, can say how many lines are showing.
pub(super) fn line_instances(scene: &Scene) -> (Vec<LineInstance>, Vec<u32>) {
    let mut lines = Vec::with_capacity(scene.segments.len());
    let mut ends = Vec::with_capacity(scene.segments.len());
    for s in &scene.segments {
        let diameter = scene.ops.get(s.op as usize).map_or(0.0, |o| o.diameter);
        let shade = shading::packed(s, diameter);
        for (a, b) in s.pieces() {
            lines.push(LineInstance {
                a: v3(a),
                b: v3(b),
                kind: roles::role_index(s.role),
                op: s.op,
                shade,
            });
        }
        ends.push(u32::try_from(lines.len()).unwrap_or(u32::MAX));
    }
    (lines, ends)
}

/// How many lines are showing when `shown` moves are.
pub(super) fn lines_shown(ends: &[u32], shown: usize) -> u32 {
    shown
        .checked_sub(1)
        .and_then(|i| ends.get(i).or(ends.last()))
        .copied()
        .unwrap_or(0)
}

/// Which of `outline`'s lines are the work zero's mark, its axes and the
/// square where they meet, or a layout's or model's quiet cross: from the
/// first of them to the last. They are drawn
/// faintly where something hides them too, so the zero is found wherever it is.
pub(super) fn zero_mark_of(outline: &[Outline]) -> std::ops::Range<u32> {
    let marks = |o: &Outline| {
        matches!(
            o.kind,
            OutlineKind::AxisX
                | OutlineKind::AxisY
                | OutlineKind::AxisZ
                | OutlineKind::Zero
                | OutlineKind::AxisUnder
                | OutlineKind::ZeroUnder
                | OutlineKind::Origin
        )
    };
    let index = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
    match (
        outline.iter().position(marks),
        outline.iter().rposition(marks),
    ) {
        (Some(first), Some(last)) => index(first)..index(last + 1),
        _ => 0..0,
    }
}

pub(super) fn outline_instances(outline: &[Outline]) -> Vec<LineInstance> {
    outline
        .iter()
        .map(|o| LineInstance {
            a: v3(o.a),
            b: v3(o.b),
            kind: kind_of(o.kind),
            op: 0,
            shade: 0,
        })
        .collect()
}

/// How much of a line shows where the part hides it: the blend constant its
/// hidden pipeline mixes it in by.
pub(super) const HIDDEN_LINE: f64 = 0.35;

/// The pipeline that draws every line, toolpaths and outlines alike, as
/// instanced quads. `hidden`, the one that draws them only where something is in
/// front, mixed in by [`HIDDEN_LINE`], and leaves the depth alone.
pub(super) fn line_pipeline_for(
    device: &wgpu::Device,
    frame_layout: &wgpu::BindGroupLayout,
    hidden: bool,
) -> wgpu::RenderPipeline {
    let line_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("camcraft lines"),
        source: wgpu::ShaderSource::Wgsl(source(LINE_SHADER).into()),
    });
    let line_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("camcraft lines"),
        bind_group_layouts: &[Some(frame_layout)],
        immediate_size: 0,
    });
    pipeline(
        device,
        &PipelineSpec {
            label: "camcraft lines",
            layout: &line_layout,
            module: &line_module,
            vertex: "vs",
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<LineInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x3, 1 => Float32x3, 2 => Uint32, 3 => Uint32, 4 => Uint32
                ],
            })],
            blend: hidden.then_some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Constant,
                    dst_factor: wgpu::BlendFactor::OneMinusConstant,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::OVER,
            }),
            depth_write: !hidden,
            compare: if hidden {
                wgpu::CompareFunction::Greater
            } else {
                wgpu::CompareFunction::LessEqual
            },
            bias: wgpu::DepthBiasState::default(),
        },
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
