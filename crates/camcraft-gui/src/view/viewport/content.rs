//! What the viewport is asked to draw, as plain data: the part, the run, the
//! material and how much of it changed, outlines, height planes, and what is
//! picked; and where the pointer is over the view, as the picker needs it.

use camcraft_core::fixtures::PlacedFixture;
use camcraft_geom::mesh::{Aabb, TriMesh};
use camcraft_sim::stock::CellRect;
use eframe::egui;
use glam::{DVec2, DVec3, Vec3};

use crate::stock::stock_view::{ColorMode, StockImage};
use crate::ui::theme;
use crate::view::camera::Projector;
use crate::view::scene::Scene;
use crate::view::shading::ColorBy;

/// What an outline line shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutlineKind {
    /// An edge of the stock.
    Stock,
    /// The grain on the stock's underside, where it says which way it runs.
    Grain,
    /// The work zero's X axis.
    AxisX,
    /// Its Y axis.
    AxisY,
    /// Its Z axis.
    AxisZ,
    /// The work zero itself: a line of no length there, drawn as a square.
    Zero,
    /// Under one of its axes, a wider line the colour of the view's ground:
    /// the axis stands apart from the paths and edges it crosses.
    AxisUnder,
    /// Under the square at the zero, likewise.
    ZeroUnder,
    /// A layout's or a model's own zero, where positions in it are measured
    /// from: a small quiet cross, no axes of its own, since a layout has no
    /// machine zero and the view cube says which way X, Y and Z run.
    Origin,
    /// A picked edge.
    Selected,
    /// The edge under the pointer.
    Hover,
    /// The machining boundary an operation is kept to, as chosen.
    Boundary,
    /// Where the tool's centre may go against it.
    Limit,
    /// Hatching over what the tool cuts outside the part.
    Channel,
    /// How near a fixture any move may come: its footprint grown by its
    /// clearance, at its top.
    Fixture,
    /// The dowel pins a block turned over is located on, and the line it
    /// turns about (decision 0125).
    Pin,
    /// An edge of one of the layout's tabs, the bars of stock left holding
    /// each model to the stock (decision 0120).
    Tab,
    /// A stock that could be picked into the setup.
    Ghost,
    /// A pass being worked out, before it is linked and cut.
    Preview,
    /// The edge of one of an operation's height planes.
    Plane(PlaneKind),
}

/// Which of an operation's heights a plane shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaneKind {
    /// Where it arrives and leaves.
    Clearance,
    /// Where it goes up to between cuts, at most, or at least with a full
    /// retraction.
    Retract,
    /// Where cutting starts.
    Top,
    /// How deep it cuts.
    Bottom,
}

impl PlaneKind {
    /// All of them, in the order their colours are kept.
    pub(super) const ALL: [PlaneKind; 4] = [
        PlaneKind::Clearance,
        PlaneKind::Retract,
        PlaneKind::Top,
        PlaneKind::Bottom,
    ];

    /// Its colour, from the toolpath palette: rapids fly at the clearance, leads
    /// come in at the top, and cuts reach the bottom.
    pub const fn color(self) -> [u8; 3] {
        match self {
            PlaneKind::Clearance => theme::PATH_RAPID,
            // Rapids stop coming down here, and feeds start.
            PlaneKind::Retract => theme::PATH_PLUNGE,
            PlaneKind::Top => theme::PATH_LEAD,
            PlaneKind::Bottom => theme::PATH_CUT,
        }
    }

    pub(super) fn index(self) -> usize {
        match self {
            PlaneKind::Clearance => 0,
            PlaneKind::Retract => 1,
            PlaneKind::Top => 2,
            PlaneKind::Bottom => 3,
        }
    }
}

/// A level plane across the stock, in the setup's frame, showing one of an
/// operation's heights.
#[derive(Debug, Clone, PartialEq)]
pub struct Plane {
    /// Which height.
    pub kind: PlaneKind,
    /// Its height.
    pub z: f64,
    /// Its corners, seen from above.
    pub lo: DVec2,
    pub hi: DVec2,
    /// What it is called in the view, beside its corner.
    pub label: String,
}

impl Plane {
    /// Its corners, round the rectangle.
    pub(super) fn corners(&self) -> [DVec3; 4] {
        let (lo, hi, z) = (self.lo, self.hi, self.z);
        [
            DVec3::new(lo.x, lo.y, z),
            DVec3::new(hi.x, lo.y, z),
            DVec3::new(hi.x, hi.y, z),
            DVec3::new(lo.x, hi.y, z),
        ]
    }
}

/// A line that is not a move: an edge of the stock, one of the work zero's axes,
/// a picked edge or the one under the pointer, a boundary, or the edge of a
/// height plane, as its [`OutlineKind`] says.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outline {
    /// One end.
    pub a: DVec3,
    /// The other.
    pub b: DVec3,
    /// What it shows.
    pub kind: OutlineKind,
}

/// What to show this frame, decided by the controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Draw the part.
    pub part: bool,
    /// Draw the stock's outline.
    pub stock: bool,
    /// Draw the work zero's axes.
    pub origin: bool,
    /// Draw the setup's fixtures, and the outlines of their clearances.
    pub fixtures: bool,
    /// Draw the layout's tabs.
    pub tabs: bool,
    /// Bit per role, in [`theme::ROLES`] order.
    pub roles: u32,
    /// Bit per operation, from zero. Operations past 32 are always shown.
    pub ops: u32,
    /// The one operation shown, whatever `ops` says: setting up, the one
    /// selected, which may be past 32.
    pub only: Option<usize>,
    /// Segments shown, in machine order.
    pub shown: usize,
    /// The cutter to draw, as an operation index, and where its tip is.
    pub cutter: Option<(usize, DVec3)>,
    /// What the moves are coloured by.
    pub color_by: ColorBy,
}

impl Default for View {
    fn default() -> Self {
        Self {
            part: true,
            stock: false,
            origin: true,
            fixtures: true,
            tabs: true,
            roles: u32::MAX,
            ops: u32::MAX,
            only: None,
            shown: usize::MAX,
            cutter: None,
            color_by: ColorBy::Kind,
        }
    }
}

/// A place on the path marked over the picture, as the checks' findings at a
/// move are while a setup is played back: clicked, the playhead goes there.
#[derive(Debug, Clone, PartialEq)]
pub struct Marker {
    /// Where it is, in the setup's frame.
    pub at: DVec3,
    /// What it is drawn in.
    pub color: [u8; 3],
    /// What it says, hovered.
    pub text: String,
    /// The playhead it goes to, clicked: the moves shown then.
    pub goes_to: usize,
}

impl Marker {
    /// How near the pointer must be to one, in points, to be over it.
    pub const REACH: f32 = 8.0;

    /// The one of `marks` the pointer at `pos` is over, the nearest, where
    /// the setup's frame is drawn as `projector` says.
    pub fn under<'m>(
        marks: &'m [Marker],
        projector: &Projector,
        pos: egui::Pos2,
    ) -> Option<&'m Marker> {
        marks
            .iter()
            .filter_map(|m| Some((m, projector.screen(m.at)?.distance(pos))))
            .filter(|(_, d)| *d <= Self::REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(m, _)| m)
    }
}

/// Features to draw over the part, in the setup's frame: what is picked, or what
/// is under the pointer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Highlight {
    /// Faces, as their triangles.
    pub faces: Vec<[Vec3; 3]>,
    /// Edges, and the boundary an operation is kept to.
    pub lines: Vec<Outline>,
    /// Points.
    pub markers: Vec<DVec3>,
}

/// The part's faces as an operation meets them, tinted under what is picked:
/// those it machines and those it keeps clear of, as triangles in the setup's
/// frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FaceTint {
    /// The faces it machines.
    pub machined: Vec<[Vec3; 3]>,
    /// The faces it keeps clear of.
    pub avoided: Vec<[Vec3; 3]>,
}

/// Where the pointer is over the view, as the picker needs it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerEvent {
    /// Through the pointer: where it starts, and a unit direction.
    pub ray: (DVec3, DVec3),
    /// Where the view's lines of sight come from, for what can be seen.
    pub sight: crate::view::camera::Sight,
    /// The pointer, in points.
    pub pos: egui::Pos2,
    /// Whether it clicked this frame: pressed and let go without dragging, so an
    /// orbit never picks.
    pub clicked: bool,
    /// Where the setup's frame is drawn.
    pub projector: Projector,
}

/// What the view says with no model to show: nothing. The tree and the
/// Models panel are where one is added, and they say so.
pub const NO_MODEL: &str = "";

/// What the viewport is asked to draw, with numbers that change whenever the
/// underlying data does, so each piece is uploaded once.
pub struct Content<'a> {
    /// The part mesh.
    pub part: Option<(u64, &'a TriMesh)>,
    /// What the view says where there is no part to draw: why not.
    pub empty: &'static str,
    /// The setup's fixtures, each a mesh in the setup's frame, drawn solid
    /// while [`View::fixtures`] is ticked.
    pub fixtures: Option<(u64, &'a [PlacedFixture])>,
    /// Which of them the panel lights: the one being edited or under the
    /// pointer there, or being placed.
    pub fixture_lit: Option<usize>,
    /// The box around it.
    pub part_bounds: Option<Aabb>,
    /// Changes when a different model is opened, and only then: the view is framed
    /// on it once. Re-running the same model must not snap the camera back.
    pub framing: u64,
    /// The run's toolpaths and cutters.
    pub scene: Option<(u64, &'a Scene)>,
    /// The stock's edges and the work zero's axes.
    pub outline: Option<(u64, &'a [Outline])>,
    /// The box around all the stock: the view frames it with the part, and its
    /// zoom and clipping reach it, however small the part is on it.
    pub stock_box: Option<Aabb>,
    /// The simulated material to draw.
    pub stock: Option<StockShow<'a>>,
    /// What is visible.
    pub view: View,
    /// Places on the path marked over the picture.
    pub marks: Vec<Marker>,
    /// The part's faces tinted by what the selected operation does to them,
    /// drawn under what is picked.
    pub tint: Option<(u64, &'a FaceTint)>,
    /// What is picked.
    pub selection: Option<(u64, &'a Highlight)>,
    /// What is under the pointer.
    pub hover: Option<(u64, &'a Highlight)>,
    /// What could be picked into the setup but is not in it, drawn faintly.
    pub ghost: Option<(u64, &'a Highlight)>,
    /// The passes of operations being worked out, as found so far, before
    /// they are made: lines of [`OutlineKind::Preview`].
    pub preview: Option<(u64, &'a Highlight)>,
    /// What to tell the person, over the view: what a click does now.
    pub hint: Option<&'a str>,
    /// An operation's heights, as planes across the stock.
    pub planes: &'a [Plane],
    /// What the quiet cross at the zero is, said while the pointer is on it:
    /// a layout's zero or a model's own ([`OutlineKind::Origin`]).
    pub zero_said: Option<&'a str>,
}

/// What changed in the material since it was last uploaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StockChange {
    /// Nothing.
    Nothing,
    /// Any of it.
    All,
    /// These cells.
    Cells(Vec<CellRect>),
}

/// The material's image, playback's, shared with its thread and locked only
/// while it is read.
pub struct StockRef<'a>(pub &'a std::sync::Mutex<StockImage>);

impl StockRef<'_> {
    /// Look at the image, locked for no longer than `f` takes.
    pub fn with<R>(&self, f: impl FnOnce(&StockImage) -> R) -> R {
        f(&self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner))
    }
}

/// Material to draw, and how much of it to upload.
pub struct StockShow<'a> {
    /// Changes whenever the image is a different one.
    pub key: u64,
    /// The material.
    pub image: StockRef<'a>,
    /// What changed in it since it was last uploaded under the same key.
    pub changed: StockChange,
    /// How to colour it.
    pub mode: ColorMode,
}

impl Content<'_> {
    /// Nothing to draw.
    pub fn empty() -> Self {
        Content {
            part: None,
            empty: NO_MODEL,
            fixtures: None,
            fixture_lit: None,
            part_bounds: None,
            framing: 0,
            scene: None,
            outline: None,
            stock_box: None,
            stock: None,
            view: View::default(),
            marks: Vec::new(),
            tint: None,
            selection: None,
            hover: None,
            ghost: None,
            preview: None,
            hint: None,
            planes: &[],
            zero_said: None,
        }
    }
}
