//! A picture of a setup, drawn by camcraft's own code with no window and no
//! graphics card (`camcraft picture`, docs/command-line.md): the material as
//! a run left it, the part, the paths, the stock's box and the setup's
//! fixtures with their clearances, seen square-on from one side or from
//! above the front right, with a legend and a scale bar under it.
//!
//! An orthographic picture needs only a depth for each pixel: everything is
//! drawn as triangles and lines into a [`Canvas`], nearest first. The
//! material is drawn column by column of the simulator's grid: the top of
//! each piece of material in a column, its bottom, and its sides where the
//! column beside it holds no material at that height, so a hollow cut from
//! the other side of the block shows from below. The top of each column is
//! coloured by the verifier's own judgement of it
//! ([`camcraft_sim::stock::classify`], with the part's lookup the verdict
//! counts by): left over above the part, below it, or cut as it should be.
//!
//! The paths are coloured by the kind of each move, or by how each stretch
//! of an operation in material meets the stock's grain
//! ([`camcraft_toolpath::load::GrainReading`], decision 0097), with an arrow
//! along the grain and what each operation drawn comes to under it.

pub mod command;
mod font;
pub mod raster;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests;

use camcraft_engine::setup::pins::Pinning;
use camcraft_geom::mesh::{Aabb, TriMesh};
use camcraft_sim::stock::{Class, Openings, PartSurface, Stock, classify, leftover_shade};
use camcraft_toolpath::fixtures::PlacedFixture;
use camcraft_toolpath::load::{Band, GrainFigures, GrainReading, Meeting, Travel};
use camcraft_toolpath::path::grain::Eased;
use camcraft_toolpath::path::grain::ways::Ways;
use camcraft_toolpath::path::toolpath::{MoveRole, Toolpath};
use camcraft_toolpath::path::walls::WallCount;
use glam::{DVec2, DVec3, dvec3};

use raster::{Canvas, Pen, Rgb, Screen};

/// Which way the picture looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum View {
    /// Down from above: +X to the right, +Y up.
    Top,
    /// From the front, looking along +Y: +X to the right, +Z up.
    Front,
    /// From the back, looking along -Y: -X to the right.
    Back,
    /// From the left, looking along +X: -Y to the right.
    Left,
    /// From the right, looking along -X: +Y to the right.
    Right,
    /// From above the front right corner, square to neither: +X and +Y to
    /// the right, +Z up.
    Iso,
}

impl View {
    /// What the legend calls it.
    fn name(self, below: bool) -> &'static str {
        match (self, below) {
            (View::Top, false) => "from above",
            (View::Top, true) => "from below",
            (View::Front, _) => "from the front",
            (View::Back, _) => "from the back",
            (View::Left, _) => "from the left",
            (View::Right, _) => "from the right",
            (View::Iso, false) => "from above the front right",
            (View::Iso, true) => "from below the front right",
        }
    }
}

/// What the picture fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Fit {
    /// Everything it shows: the stock's box, the part and the paths.
    All,
    /// The part alone; what reaches past it is cut off at the edges.
    Part,
}

/// What a picture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct Shown {
    /// The part, as its models are laid out in the setup.
    pub part: bool,
    /// The material as the run left it.
    pub stock: bool,
    /// The paths, coloured by what each move does.
    pub paths: bool,
    /// The stock's box, its edges.
    pub outline: bool,
    /// The setup's fixtures, each solid with its clearance outlined at its
    /// top.
    pub fixtures: bool,
}

/// One thing `--show` takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Show {
    /// The part.
    Part,
    /// The stock as cut.
    Stock,
    /// The paths.
    Paths,
    /// The stock's box.
    Outline,
    /// The setup's fixtures and their clearances.
    Fixtures,
}

impl Shown {
    /// What `shows` ask for.
    pub fn of(shows: &[Show]) -> Self {
        let mut s = Self::default();
        for show in shows {
            match show {
                Show::Part => s.part = true,
                Show::Stock => s.stock = true,
                Show::Paths => s.paths = true,
                Show::Outline => s.outline = true,
                Show::Fixtures => s.fixtures = true,
            }
        }
        s
    }
}

/// What the paths are coloured by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum ColorBy {
    /// The kind of each move: cut, lead, plunge and the rest.
    #[default]
    Kind,
    /// How each cutting stretch meets the stock's grain: with it,
    /// neither, or against it, climbing or conventional.
    Grain,
    /// The order the cuts are made in: from the first to the last along a
    /// ramp of colours, each place the tool comes down numbered in turn.
    Order,
}

/// How a picture is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    /// Which way it looks.
    pub view: View,
    /// From underneath: [`View::Top`] and [`View::Iso`] only.
    pub below: bool,
    /// What it shows.
    pub shown: Shown,
    /// How wide it is, in pixels.
    pub width: u32,
    /// How high, in pixels, the legend included: as the scene's shape asks
    /// where not given.
    pub height: Option<u32>,
    /// What it fits.
    pub fit: Fit,
    /// What the paths are coloured by.
    pub color_by: ColorBy,
}

/// How the paths meet the stock's grain, for a picture coloured by it.
#[derive(Debug, Clone, Default)]
pub struct Grained {
    /// Each path's reading, in the order of [`Scene::paths`]: nothing where
    /// it has none.
    pub readings: Vec<Option<GrainReading>>,
    /// The grain's arrows: which way it runs, a unit vector in the level,
    /// and where, a block's top middle; at the drawing's top left where not
    /// given, the grain running one way over all of it.
    pub arrows: Vec<(Option<DVec3>, DVec2)>,
    /// Each path's operation's cutting feed, in mm/min, where *Use grain
    /// direction* eased it: a stretch against the grain cut slower than it
    /// is marked. In the order of [`Scene::paths`].
    pub eased_below: Vec<Option<f64>>,
    /// What the legend says each operation drawn comes to, by name, what
    /// easing its feeds did, where it did, and what turning it to climb
    /// against the grain did, where it was asked.
    pub figures: Vec<(String, GrainFigures, Option<Eased>, Option<Ways>)>,
    /// What reading each operation drawn's closed passes round walls against
    /// the grain came to, by name, where it read any.
    pub walls: Vec<(String, WallCount)>,
}

/// What a picture is of, in a setup's frame.
#[derive(Debug, Clone, Copy)]
pub struct Scene<'a> {
    /// The material, as the run left it.
    pub material: Option<&'a Stock>,
    /// The part, as its models are laid out in the setup.
    pub part: &'a TriMesh,
    /// The part as the verifier judges material against it.
    pub surface: &'a PartSurface,
    /// How far below the part material may be before it is cut into it, in
    /// millimetres.
    pub budget: f64,
    /// How far above the part material is before it counts as left over, in
    /// millimetres: the run's ([`camcraft_engine::run::leftover_limit`]).
    pub leftover: f64,
    /// Where the part has an opening no tool of the setup fits into: stock
    /// standing there more than `leftover` above their floor is left over
    /// too (CC258), though no part is under it.
    pub openings: Option<&'a Openings>,
    /// The paths, in the order they are cut.
    pub paths: &'a [&'a Toolpath],
    /// Each block of stock, its box: each stock of each of its places.
    pub stock_boxes: &'a [Aabb],
    /// The setup's fixtures, where it stands each in its frame.
    pub fixtures: &'a [PlacedFixture],
    /// The dowel pins it bores the holes for or is located on, and the line
    /// the block turns about, where it does either (decision 0125).
    pub pins: Option<&'a Pinning>,
    /// The legend's first line: what the picture is of.
    pub caption: &'a str,
    /// How the paths meet the grain, where they are coloured by it.
    pub grain: Option<&'a Grained>,
}

/// The background.
const BACKGROUND: Rgb = [0xF4, 0xF5, 0xF7];
/// The legend's strip.
const STRIP: Rgb = [0xE4, 0xE6, 0xEA];
/// The legend's words.
const INK: Rgb = [0x22, 0x26, 0x2E];
/// Material cut as it should be, or off the part.
const MATERIAL: Rgb = [0xB4, 0xB8, 0xC2];
/// The part.
const PART: Rgb = [0x7E, 0x9C, 0xC8];
/// Material left above the part by just over the limit...
const LEFTOVER_LOW: Rgb = [0xC8, 0xA8, 0x00];
/// ...and by [`camcraft_sim::stock::LEFTOVER_SATURATES`] or more.
const LEFTOVER_HIGH: Rgb = [0xFF, 0xE0, 0x40];
/// Material cut below the part: magenta, so neither is taken for a rapid's
/// red or a plunge's orange.
const GOUGE: Rgb = [0xD0, 0x20, 0xB0];
/// The stock's box.
const OUTLINE: Rgb = [0x50, 0x56, 0x62];
/// A fixture and its clearance: the app's fixture colour (its
/// `theme::FIXTURE`), a muted violet that is neither the part's, the
/// material's nor any move's.
const FIXTURE: Rgb = [0x9A, 0x7C, 0xE0];
/// How far behind what is drawn a line may be and still be seen, in
/// millimetres: a path along a surface it cuts, or the box's edge along an
/// uncut face, is not hidden by that surface.
const HIDDEN_BY: f64 = 0.5;

/// Each kind of move's colour and name, in the order the legend lists them.
/// A retract is brown, a darker kin of the plunge's orange, and no violet,
/// which could not be told from a fixture's at a glance.
const ROLES: [(Rgb, &str); 6] = [
    ([0x16, 0x9C, 0x3A], "cut"),
    ([0x14, 0x86, 0xD0], "lead, ramp, link"),
    ([0xD8, 0x7A, 0x00], "plunge"),
    ([0x8B, 0x57, 0x2A], "retract"),
    ([0xE0, 0x30, 0x30], "rapid, dashed"),
    ([0x10, 0x10, 0x10], "unlinked"),
];

/// The colour a move of `role` is drawn in.
fn role_color(role: MoveRole) -> Rgb {
    let i = match role {
        MoveRole::Cut => 0,
        MoveRole::Lead | MoveRole::Ramp | MoveRole::Transition => 1,
        MoveRole::Plunge => 2,
        MoveRole::Retract => 3,
        MoveRole::Rapid => 4,
        MoveRole::Link => 5,
    };
    ROLES.get(i).map_or([0, 0, 0], |(c, _)| *c)
}

/// How a picture looks at the setup: the way it looks, `d`, and the picture's
/// right, `r`, and up, `u`, all of length one, square to each other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// The way it looks.
    pub d: DVec3,
    /// The picture's right.
    pub r: DVec3,
    /// The picture's up.
    pub u: DVec3,
}

impl Camera {
    /// The camera `view` looks with, from underneath where `below`.
    pub fn of(view: View, below: bool) -> Self {
        let z = if below { 1.0 } else { -1.0 };
        let (d, up) = match view {
            View::Top => (dvec3(0.0, 0.0, z), DVec3::Y),
            View::Front => (DVec3::Y, DVec3::Z),
            View::Back => (DVec3::NEG_Y, DVec3::Z),
            View::Left => (DVec3::X, DVec3::Z),
            View::Right => (DVec3::NEG_X, DVec3::Z),
            View::Iso => (dvec3(-1.0, 1.0, z).normalize(), DVec3::Z),
        };
        let r = d.cross(up).normalize();
        let u = r.cross(d).normalize();
        Self { d, r, u }
    }

    /// Where `p` is seen: across, up and how far along the way it looks.
    fn see(&self, p: DVec3) -> DVec3 {
        dvec3(p.dot(self.r), p.dot(self.u), p.dot(self.d))
    }

    /// Which way the light comes from, of length one: from behind the eye,
    /// above it and to its right, so a face turned to the picture's right
    /// is lit more than one turned to its left.
    fn light(&self) -> DVec3 {
        (self.d * -0.6 + self.u * 0.7 + self.r * 0.3).normalize()
    }
}

/// How the setup is laid on the picture: the camera, and the scale and
/// place that put what it fits in the drawing's area.
#[derive(Debug, Clone, Copy)]
struct Frame {
    camera: Camera,
    /// Pixels to the millimetre.
    scale: f64,
    /// The seen point at the drawing's top left.
    left: f64,
    top: f64,
    /// The margin, in pixels.
    margin: f64,
}

impl Frame {
    fn screen(&self, p: DVec3) -> Screen {
        let s = self.camera.see(p);
        Screen {
            x: self.margin + (s.x - self.left) * self.scale,
            y: self.margin + (self.top - s.y) * self.scale,
            z: s.z,
        }
    }
}

/// The eight corners of `b`.
fn corners(b: &Aabb) -> [DVec3; 8] {
    let (lo, hi) = (b.min, b.max);
    [
        dvec3(lo.x, lo.y, lo.z),
        dvec3(hi.x, lo.y, lo.z),
        dvec3(lo.x, hi.y, lo.z),
        dvec3(hi.x, hi.y, lo.z),
        dvec3(lo.x, lo.y, hi.z),
        dvec3(hi.x, lo.y, hi.z),
        dvec3(lo.x, hi.y, hi.z),
        dvec3(hi.x, hi.y, hi.z),
    ]
}

/// The legend's scale: each of its pixels this many of the picture's.
fn text_scale(width: u32) -> i64 {
    i64::from((width / 800).max(1))
}

/// The legend's height, in pixels, for a picture `width` wide: three rows.
fn legend_height(width: u32) -> u32 {
    legend_height_of(width, 0)
}

/// [`legend_height`], with `more` rows.
fn legend_height_of(width: u32, more: usize) -> u32 {
    let s = u32::try_from(text_scale(width)).unwrap_or(1);
    let rows = 3 + u32::try_from(more).unwrap_or(0);
    s * (rows * 13 + 8)
}

/// How many rows the legend has past its three, for `scene` drawn as
/// `options` ask: one for each operation's figures by the grain.
fn more_rows(scene: &Scene<'_>, options: &Options) -> usize {
    match (options.color_by, scene.grain) {
        (ColorBy::Grain, Some(g)) if options.shown.paths => {
            g.figures.len()
                + g.figures.iter().filter(|f| f.2.is_some()).count()
                + g.figures.iter().filter(|f| f.3.is_some()).count()
                + g.walls.len()
        }
        _ => 0,
    }
}

/// What `options` fit of `scene`, as `camera` sees it: the least and
/// greatest across, up and away, in millimetres.
fn extent(scene: &Scene<'_>, options: &Options, camera: &Camera) -> Option<(DVec3, DVec3)> {
    let mut points: Vec<DVec3> = Vec::new();
    if let Some(b) = scene.part.bounds() {
        points.extend(corners(&b));
    }
    if options.fit == Fit::All {
        for b in scene.stock_boxes {
            points.extend(corners(b));
        }
        if options.shown.fixtures {
            for f in scene.fixtures {
                if let Some(b) = f.mesh.bounds() {
                    points.extend(corners(&b));
                }
                for (ring, top) in f.clearance_outlines() {
                    points.extend(ring.iter().map(|p| p.extend(top)));
                }
            }
        }
        if options.shown.paths {
            // Each move's end, and an arc's chords a millimetre from it, so
            // a lead that bulges past the stock is in the picture.
            for path in scene.paths {
                for (from, m) in path.steps() {
                    match from {
                        Some(from) => points.extend(m.chords(from, 1.0)),
                        None => points.push(m.to),
                    }
                }
            }
        }
    }
    let mut seen = points.iter().map(|p| camera.see(*p));
    let first = seen.next()?;
    Some(seen.fold((first, first), |(lo, hi), s| (lo.min(s), hi.max(s))))
}

/// The least a drawing above the legend may be, in pixels, between its
/// margins.
const LEAST_DRAWING: u32 = 64;

/// The least height of a picture `width` wide, in pixels: its legend, its
/// margins above and below the drawing, and [`LEAST_DRAWING`] between them.
pub fn least_height(width: u32) -> u32 {
    // Two margins of 3% of a width of at most a few thousand pixels: a
    // whole number of pixels, rounded up.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let margins = (2.0 * margin_of(width)).ceil() as u32;
    legend_height(width) + margins + LEAST_DRAWING
}

/// The margin round the drawing of a picture `width` wide, in pixels.
fn margin_of(width: u32) -> f64 {
    f64::from(width) * 0.03
}

/// `scene` drawn as `options` ask; refused where the height asked for leaves
/// no room to draw in above the legend ([`least_height`]).
pub fn draw(scene: &Scene<'_>, options: &Options) -> Result<Canvas, String> {
    let camera = Camera::of(options.view, options.below);
    let width = options.width.max(64);
    let legend = legend_height_of(width, more_rows(scene, options));
    let least = least_height(width) + (legend - legend_height(width));
    if let Some(h) = options.height.filter(|&h| h < least) {
        return Err(format!(
            "a picture {width} pixels wide is at least {least} high, its legend \
             included: {h} leaves no room to draw in"
        ));
    }
    let (lo, hi) = extent(scene, options, &camera).unwrap_or((DVec3::ZERO, DVec3::ONE));
    let size = (hi - lo).truncate().max(DVec2::splat(1.0e-3));
    let margin = margin_of(width);
    let across = f64::from(width) - 2.0 * margin;
    // As high as the scene's shape asks where not given: no less than a
    // quarter of its width, nor more than twice, nor less than the least.
    let height = options.height.unwrap_or_else(|| {
        let drawing = (across * size.y / size.x + 2.0 * margin).ceil();
        let drawing = drawing.clamp(f64::from(width) / 4.0, f64::from(width) * 2.0);
        // A whole number of pixels, no more than twice the width.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let drawing = drawing as u32;
        (drawing + legend).max(least)
    });
    let down = f64::from(height - legend) - 2.0 * margin;
    let scale = (across / size.x).min(down / size.y);
    // Centred in the drawing's area.
    let left = lo.x - (across / scale - size.x) / 2.0;
    let top = hi.y + (down / scale - size.y) / 2.0;
    let frame = Frame {
        camera,
        scale,
        left,
        top,
        margin,
    };
    let mut canvas = Canvas::new(width, height, BACKGROUND);
    let light = camera.light();
    // Lit from above the eye's right, and darker the further away, so a
    // floor reads below the top round it even seen square from above.
    let (near, far) = (lo.z, hi.z.max(lo.z + 1.0e-3));
    let shade = |color: Rgb, n: DVec3, at: DVec3| {
        let away = ((at.dot(camera.d) - near) / (far - near)).clamp(0.0, 1.0);
        let lit = (0.55 + 0.45 * n.dot(light).max(0.0)) * (1.0 - 0.3 * away);
        color.map(|c| {
            // Between none and the colour itself.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let v = (f64::from(c) * lit).round().clamp(0.0, 255.0) as u8;
            v
        })
    };
    if options.shown.stock
        && let Some(stock) = scene.material
    {
        draw_material(&mut canvas, &frame, stock, scene, &shade);
    }
    if options.shown.part {
        // Pushed back a little where the material is drawn too, so material
        // cut to the part is seen as material, and the part only where the
        // material is under it.
        let behind = if options.shown.stock { 0.05 } else { 0.0 };
        draw_part(&mut canvas, &frame, scene.part, behind, &shade);
    }
    if options.shown.fixtures {
        for f in scene.fixtures {
            draw_solid(&mut canvas, &frame, &f.mesh, FIXTURE, 0.0, &shade);
        }
    }
    // Every edge where what is seen steps away by more than a few pixels'
    // worth, the outline round it included, drawn darker.
    canvas.edges((4.0 / scale).max(0.3), 0.55);
    // Two pixels wide at the default 1600, so a line is still seen when the
    // picture is shown at half its size, where a line one pixel wide, as
    // every other row of a facing, falls between the pixels kept.
    let thin = (width / 800).max(1);
    if options.shown.outline {
        for b in scene.stock_boxes {
            draw_outline(&mut canvas, &frame, b, thin);
        }
    }
    if options.shown.fixtures {
        draw_clearances(&mut canvas, &frame, scene.fixtures, thin);
        if let Some(pins) = scene.pins {
            draw_pins(&mut canvas, &frame, pins, 2 * thin);
        }
    }
    if options.shown.paths {
        // From above every path is seen; from anywhere else what is behind
        // the material is hidden, but for a hair: a path lies on what it
        // cuts.
        let hidden = (!matches!(options.view, View::Top) || options.below).then_some(HIDDEN_BY);
        match (options.color_by, scene.grain) {
            (ColorBy::Grain, Some(grained)) => {
                draw_grained(&mut canvas, &frame, (scene.paths, grained), thin, hidden);
                draw_arrows(&mut canvas, &frame, &grained.arrows, thin);
            }
            (ColorBy::Order, _) => draw_ordered(&mut canvas, &frame, scene.paths, thin, hidden),
            _ => {
                for path in scene.paths {
                    draw_path(&mut canvas, &frame, path, thin, hidden);
                }
            }
        }
    }
    draw_legend(&mut canvas, &frame, scene, options);
    Ok(canvas)
}

/// The material, column by column.
fn draw_material(
    canvas: &mut Canvas,
    frame: &Frame,
    stock: &Stock,
    scene: &Scene<'_>,
    shade: &dyn Fn(Rgb, DVec3, DVec3) -> Rgb,
) {
    let field = stock.top();
    let (nx, ny, pitch, origin) = (field.nx(), field.ny(), field.pitch(), field.origin());
    let half = pitch / 2.0;
    let d = frame.camera.d;
    let judge = scene.surface.lookup(field, scene.leftover);
    let column = |ix: i64, iy: i64| -> Vec<(f64, f64)> {
        match (u32::try_from(ix), u32::try_from(iy)) {
            (Ok(x), Ok(y)) => stock.intervals(x, y).collect(),
            _ => Vec::new(),
        }
    };
    let top = |ix: i64, iy: i64| match (u32::try_from(ix), u32::try_from(iy)) {
        (Ok(x), Ok(y)) => field.get(x, y),
        _ => None,
    };
    // A quad, its corners in order round it, facing `n`: drawn only where
    // it faces the eye.
    let quad = |canvas: &mut Canvas, q: [DVec3; 4], n: DVec3, color: Rgb| {
        if n.dot(d) >= 0.0 {
            return;
        }
        let [a, b, c, e] = q.map(|p| frame.screen(p));
        canvas.triangle([a, b, c], color);
        canvas.triangle([a, c, e], color);
    };
    for iy in 0..i64::from(ny) {
        for ix in 0..i64::from(nx) {
            let here = column(ix, iy);
            let Some(&(_, highest)) = here.last() else {
                continue;
            };
            // Cell centres: whole numbers of cells from the grid's origin.
            #[allow(clippy::cast_precision_loss)]
            let (x, y) = (origin.x + ix as f64 * pitch, origin.y + iy as f64 * pitch);
            let (x0, x1, y0, y1) = (x - half, x + half, y - half, y + half);
            // The top of the column, coloured as the verifier judges it,
            // and shaded by the slope its neighbours give it.
            let judged = {
                let near = judge(
                    u32::try_from(ix).unwrap_or(0),
                    u32::try_from(iy).unwrap_or(0),
                    DVec2::new(x, y),
                    highest,
                    scene.budget,
                );
                let class = classify(highest, near, scene.budget, scene.leftover);
                // Off the part, where it has an opening no tool fits into,
                // what stands in it is measured from the opening's floor.
                let opened = scene
                    .openings
                    .filter(|o| {
                        class == Class::OffPart
                            && o.holds(
                                u32::try_from(ix).unwrap_or(0),
                                u32::try_from(iy).unwrap_or(0),
                            )
                    })
                    .map(|o| highest - o.floor())
                    .filter(|above| *above > scene.leftover);
                match opened {
                    Some(above) => class_color(Class::Leftover, above, scene.leftover),
                    None => class_color(
                        class,
                        near.map_or(0.0, |(t, _)| highest - t),
                        scene.leftover,
                    ),
                }
            };
            let slope = |a: Option<f64>, b: Option<f64>| {
                let steep = 3.0 * pitch;
                let a = a.filter(|h| (h - highest).abs() <= steep);
                let b = b.filter(|h| (h - highest).abs() <= steep);
                match (a, b) {
                    (Some(a), Some(b)) => (b - a) / (2.0 * pitch),
                    (Some(a), None) => (highest - a) / pitch,
                    (None, Some(b)) => (b - highest) / pitch,
                    (None, None) => 0.0,
                }
            };
            let gx = slope(top(ix - 1, iy), top(ix + 1, iy));
            let gy = slope(top(ix, iy - 1), top(ix, iy + 1));
            let smooth = dvec3(-gx, -gy, 1.0).normalize();
            for (k, &(lo, hi)) in here.iter().enumerate() {
                let last = k + 1 == here.len();
                if n_faces(DVec3::Z, d) {
                    let (color, n) = if last {
                        (judged, smooth)
                    } else {
                        (MATERIAL, DVec3::Z)
                    };
                    quad(
                        canvas,
                        [
                            dvec3(x0, y0, hi),
                            dvec3(x1, y0, hi),
                            dvec3(x1, y1, hi),
                            dvec3(x0, y1, hi),
                        ],
                        DVec3::Z,
                        shade(color, n, dvec3(x, y, hi)),
                    );
                }
                quad(
                    canvas,
                    [
                        dvec3(x0, y0, lo),
                        dvec3(x0, y1, lo),
                        dvec3(x1, y1, lo),
                        dvec3(x1, y0, lo),
                    ],
                    DVec3::NEG_Z,
                    shade(MATERIAL, DVec3::NEG_Z, dvec3(x, y, lo)),
                );
            }
            // Each side, where the column beside it holds no material at the
            // height this one does.
            let sides = [
                (1, 0, DVec3::X, [(x1, y0), (x1, y1)]),
                (-1, 0, DVec3::NEG_X, [(x0, y1), (x0, y0)]),
                (0, 1, DVec3::Y, [(x1, y1), (x0, y1)]),
                (0, -1, DVec3::NEG_Y, [(x0, y0), (x1, y0)]),
            ];
            for (dx, dy, n, [(ax, ay), (bx, by)]) in sides {
                if !n_faces(n, d) {
                    continue;
                }
                let beside = column(ix + dx, iy + dy);
                for (lo, hi) in uncovered(&here, &beside) {
                    quad(
                        canvas,
                        [
                            dvec3(ax, ay, lo),
                            dvec3(bx, by, lo),
                            dvec3(bx, by, hi),
                            dvec3(ax, ay, hi),
                        ],
                        n,
                        shade(MATERIAL, n, dvec3(ax, ay, hi)),
                    );
                }
            }
        }
    }
}

/// Whether a face whose outside is `n` is seen looking along `d`.
fn n_faces(n: DVec3, d: DVec3) -> bool {
    n.dot(d) < 0.0
}

/// The pieces of `here`, each `(bottom, top)` rising, that `beside` does not
/// cover.
fn uncovered(here: &[(f64, f64)], beside: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for &(lo, hi) in here {
        let mut from = lo;
        for &(a, b) in beside {
            if b <= from || a >= hi {
                continue;
            }
            if a > from {
                out.push((from, a));
            }
            from = from.max(b);
            if from >= hi {
                break;
            }
        }
        if from < hi {
            out.push((from, hi));
        }
    }
    out
}

/// A column's top's colour, as the verifier judges it: `class`, left over
/// by `above` millimetres where it is, more than `limit`.
fn class_color(class: Class, above: f64, limit: f64) -> Rgb {
    match class {
        Class::Gouge => GOUGE,
        Class::Leftover => {
            let t = leftover_shade(above, limit);
            let mix = |a: u8, b: u8| {
                // Between two bytes.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let v = (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round() as u8;
                v
            };
            let ([r0, g0, b0], [r1, g1, b1]) = (LEFTOVER_LOW, LEFTOVER_HIGH);
            [mix(r0, r1), mix(g0, g1), mix(b0, b1)]
        }
        Class::OnPart | Class::OffPart => MATERIAL,
    }
}

/// The part's triangles, each shaded by its own normal, `behind` millimetres
/// further from the eye than it is.
fn draw_part(
    canvas: &mut Canvas,
    frame: &Frame,
    part: &TriMesh,
    behind: f64,
    shade: &dyn Fn(Rgb, DVec3, DVec3) -> Rgb,
) {
    draw_solid(canvas, frame, part, PART, behind, shade);
}

/// Each fixture's clearance, a closed line round its footprint grown by it
/// at its top ([`PlacedFixture::clearance_outlines`]), hidden where the
/// material, the part or a fixture stands in front of it, as the stock's box
/// is.
fn draw_clearances(canvas: &mut Canvas, frame: &Frame, fixtures: &[PlacedFixture], width: u32) {
    let pen = Pen {
        color: FIXTURE,
        width,
        hidden: Some(HIDDEN_BY),
        dash: None,
    };
    for (ring, top) in fixtures.iter().flat_map(PlacedFixture::clearance_outlines) {
        let next = ring.iter().cycle().skip(1);
        for (a, b) in ring.iter().zip(next) {
            canvas.line(
                frame.screen(a.extend(top)),
                frame.screen(b.extend(top)),
                pen,
                0.0,
            );
        }
    }
}

/// How many sides a pin's circle is drawn with.
const PIN_SIDES: u32 = 32;

/// The dowel pins and the line the block turns about, in the fixtures'
/// colour, twice as wide as a clearance: the line across the stock's top,
/// each hole a circle at the top and at its bottom, hidden where what is
/// drawn stands in front of them, as a clearance is.
fn draw_pins(canvas: &mut Canvas, frame: &Frame, pins: &Pinning, width: u32) {
    let pen = Pen {
        color: FIXTURE,
        width,
        hidden: Some(HIDDEN_BY),
        dash: None,
    };
    let [a, b] = pins.line();
    canvas.line(
        frame.screen(a.extend(pins.top)),
        frame.screen(b.extend(pins.top)),
        pen,
        0.0,
    );
    let r = 0.5 * pins.hole;
    for c in pins.centres().into_iter().flatten() {
        let at = |k: u32, z: f64| {
            let t = std::f64::consts::TAU * f64::from(k) / f64::from(PIN_SIDES);
            frame.screen((c + r * glam::DVec2::new(t.cos(), t.sin())).extend(z))
        };
        for z in [pins.top, pins.bottom] {
            for k in 0..PIN_SIDES {
                canvas.line(at(k, z), at(k + 1, z), pen, 0.0);
            }
        }
    }
}

/// `mesh`'s triangles in `color`, each shaded by its own normal, `behind`
/// millimetres further from the eye than it is.
fn draw_solid(
    canvas: &mut Canvas,
    frame: &Frame,
    mesh: &TriMesh,
    color: Rgb,
    behind: f64,
    shade: &dyn Fn(Rgb, DVec3, DVec3) -> Rgb,
) {
    let d = frame.camera.d;
    for i in 0..mesh.len() {
        let Some([a, b, c]) = mesh.triangle(i) else {
            continue;
        };
        let n = (b - a).cross(c - a);
        if n.length_squared() <= 0.0 {
            continue;
        }
        let n = n.normalize();
        // Seen from either side: a mesh's winding is not relied on.
        let n = if n.dot(d) > 0.0 { -n } else { n };
        let [mut sa, mut sb, mut sc] = [a, b, c].map(|p| frame.screen(p));
        for s in [&mut sa, &mut sb, &mut sc] {
            s.z += behind;
        }
        canvas.triangle([sa, sb, sc], shade(color, n, a));
    }
}

/// The stock's box, its twelve edges, hidden where the material or the part
/// stands in front of them.
fn draw_outline(canvas: &mut Canvas, frame: &Frame, b: &Aabb, width: u32) {
    let c = corners(b);
    let edges = [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    // Hidden behind the material and the part as a path is, so no edge is
    // drawn across what stands in front of it.
    let pen = Pen {
        color: OUTLINE,
        width,
        hidden: Some(HIDDEN_BY),
        dash: None,
    };
    for (i, j) in edges {
        if let (Some(a), Some(b)) = (c.get(i), c.get(j)) {
            canvas.line(frame.screen(*a), frame.screen(*b), pen, 0.0);
        }
    }
}

/// `path`, each move in its role's colour, rapids dashed, arcs as chords a
/// pixel from them; what is behind something drawn by more than `hidden`
/// millimetres left out, where it is given.
fn draw_path(canvas: &mut Canvas, frame: &Frame, path: &Toolpath, width: u32, hidden: Option<f64>) {
    let tolerance = 1.0 / frame.scale;
    let dash = 4.0 * f64::from(width);
    let mut along = 0.0;
    for (from, m) in path.steps() {
        let Some(mut at) = from else { continue };
        let pen = Pen {
            color: role_color(m.role),
            width,
            hidden,
            dash: (m.role == MoveRole::Rapid).then_some(dash),
        };
        for p in m.chords(at, tolerance) {
            along = canvas.line(frame.screen(at), frame.screen(p), pen, along);
            at = p;
        }
    }
}

/// A path's colour where it makes a surface with the grain: a blue, which an
/// eye that does not tell red from green tells from the against's vermilion
/// as well as any eye does.
const WITH: Rgb = [0x00, 0x72, 0xB2];
/// Where it makes one neither with nor against it: a dark grey, quiet, and
/// seen on the material's light grey.
const NEITHER: Rgb = [0x4A, 0x4C, 0x52];
/// Where it makes one against the grain: vermilion; drawn twice as wide cut
/// conventional, where torn grain is found.
const AGAINST: Rgb = [0xD5, 0x5E, 0x00];
/// Down the middle of a stretch against the grain that *Use grain
/// direction* cut slower: white, seen on the vermilion.
const EASED: Rgb = [0xFF, 0xFF, 0xFF];
/// The layer the eased marks are drawn in, after every colour's.
const EASED_LAYER: usize = 5;
/// Where it is in no material, or a move the run did not read: faint.
const UNREAD: Rgb = [0xC6, 0xCA, 0xD2];

/// The colour and the width a stretch that meets the grain as `m` says is
/// drawn in, `thin` the picture's thinnest line: faint and thin in no
/// material.
fn grain_pen(m: Option<Meeting>, thin: u32) -> (Rgb, u32) {
    match m.map(|m| (m.band, m.travel)) {
        None => (UNREAD, thin),
        Some((Band::With, _)) => (WITH, 2 * thin),
        Some((Band::Neutral, _)) => (NEITHER, 2 * thin),
        Some((Band::Against, Travel::Conventional)) => (AGAINST, 4 * thin),
        Some((Band::Against, _)) => (AGAINST, 2 * thin),
    }
}

/// Which pass a stretch that meets the grain as `m` says is drawn in, so
/// what is to be looked at first is drawn over the rest: in no material,
/// neither, with, against climbing or across, against conventional.
fn grain_layer(m: Option<Meeting>) -> usize {
    match m.map(|m| (m.band, m.travel)) {
        None => 0,
        Some((Band::Neutral, _)) => 1,
        Some((Band::With, _)) => 2,
        Some((Band::Against, Travel::Conventional)) => 4,
        Some((Band::Against, _)) => 3,
    }
}

/// `paths`, each stretch of each move that the path's reading in `grained`
/// reads in the colour of how it meets the grain ([`grain_pen`]), a move it
/// has nothing for faint and thin, rapids dashed; in passes, the against
/// last ([`grain_layer`]); what is behind something drawn by more than
/// `hidden` millimetres left out, where it is given.
fn draw_grained(
    canvas: &mut Canvas,
    frame: &Frame,
    (paths, grained): (&[&Toolpath], &Grained),
    thin: u32,
    hidden: Option<f64>,
) {
    let tolerance = 1.0 / frame.scale;
    let dash = 4.0 * f64::from(thin);
    // Each colour a layer, the eased marks last over them all: a sample is
    // a few pixels long, and the next one's ends would cover its mark.
    for layer in 0..=EASED_LAYER {
        for (p, path) in paths.iter().enumerate() {
            let reading = grained.readings.get(p).and_then(Option::as_ref);
            let mut along = 0.0;
            for (i, (from, m)) in path.steps().enumerate() {
                let Some(from) = from else { continue };
                let samples = reading.map_or(&[][..], |r| r.samples(i));
                if samples.is_empty() {
                    if layer != 0 {
                        continue;
                    }
                    let pen = Pen {
                        color: UNREAD,
                        width: thin,
                        hidden,
                        dash: (m.role == MoveRole::Rapid).then_some(dash),
                    };
                    let mut at = from;
                    for q in m.chords(at, tolerance) {
                        along = canvas.line(frame.screen(at), frame.screen(q), pen, along);
                        at = q;
                    }
                    continue;
                }
                #[allow(clippy::cast_precision_loss)]
                let n = samples.len() as f64;
                for (j, s) in (0u32..).zip(samples) {
                    let (t0, t1) = (f64::from(j) / n, f64::from(j + 1) / n);
                    let (a, b) = (m.point_at(from, t0), m.point_at(from, t1));
                    let (color, width) = grain_pen(*s, thin);
                    if layer == EASED_LAYER {
                        // Against the grain and cut slower than the
                        // operation's feed, eased: white down its middle.
                        let eased = grained
                            .eased_below
                            .get(p)
                            .copied()
                            .flatten()
                            .is_some_and(|feed| m.feed.is_some_and(|f| f < feed));
                        if eased && s.is_some_and(|s| s.band == Band::Against) {
                            let mark = Pen {
                                color: EASED,
                                width: thin.max(width / 3),
                                hidden,
                                dash: None,
                            };
                            canvas.line(frame.screen(a), frame.screen(b), mark, 0.0);
                        }
                        continue;
                    }
                    if grain_layer(*s) != layer {
                        continue;
                    }
                    let pen = Pen {
                        color,
                        width,
                        hidden,
                        dash: None,
                    };
                    canvas.line(frame.screen(a), frame.screen(b), pen, 0.0);
                }
            }
        }
    }
}

/// The first cut's colour, drawn by the order of the cuts: a blue...
const FIRST: Rgb = [0x00, 0x5A, 0xC8];
/// ...and the last's, vermilion, the ramp between them through a muted
/// purple, which an eye that does not tell red from green follows as well.
const LAST: Rgb = [0xD5, 0x5E, 0x00];
/// How many numbers a picture by the order of the cuts carries at most: past
/// so many, every so many'th place the tool comes down is numbered.
const MOST_NUMBERS: usize = 80;

/// The colour a cut `t` of the way from the first to the last is drawn in.
fn order_color(t: f64) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| {
        let v = f64::from(a) + (f64::from(b) - f64::from(a)) * t;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let v = v.round().clamp(0.0, 255.0) as u8;
        v
    };
    [
        mix(FIRST[0], LAST[0]),
        mix(FIRST[1], LAST[1]),
        mix(FIRST[2], LAST[2]),
    ]
}

/// Whether a move of `role` cuts, or goes along with the tool down: drawn
/// in the order's colours.
fn down(role: MoveRole) -> bool {
    matches!(
        role,
        MoveRole::Cut | MoveRole::Lead | MoveRole::Ramp | MoveRole::Transition
    )
}

/// `paths`, in the order they are cut: each move with the tool down in the
/// colour of how far along all of them it is, first to last
/// ([`order_color`]), the rest faint and thin, rapids dashed; and each
/// place the tool comes down numbered in turn, every so many'th where there
/// are more than [`MOST_NUMBERS`]. What is behind something drawn by more
/// than `hidden` millimetres left out, where it is given.
fn draw_ordered(
    canvas: &mut Canvas,
    frame: &Frame,
    paths: &[&Toolpath],
    thin: u32,
    hidden: Option<f64>,
) {
    let tolerance = 1.0 / frame.scale;
    let dash = 4.0 * f64::from(thin);
    // How long all the moves with the tool down are, and where each place it
    // comes down is.
    let mut total = 0.0;
    let mut starts: Vec<DVec3> = Vec::new();
    for path in paths {
        let mut was = false;
        for (from, m) in path.steps() {
            let Some(from) = from else { continue };
            let is = down(m.role);
            if is {
                total += m.length(from);
                if !was {
                    starts.push(from);
                }
            }
            was = is;
        }
    }
    let mut along = 0.0;
    let mut dashed = 0.0;
    for path in paths {
        for (from, m) in path.steps() {
            let Some(mut at) = from else { continue };
            let is = down(m.role);
            let pen = Pen {
                color: if is {
                    order_color(if total > 0.0 { along / total } else { 0.0 })
                } else {
                    UNREAD
                },
                width: if is { 2 * thin } else { thin },
                hidden,
                dash: (m.role == MoveRole::Rapid).then_some(dash),
            };
            if is {
                along += m.length(at);
            }
            for p in m.chords(at, tolerance) {
                dashed = canvas.line(frame.screen(at), frame.screen(p), pen, dashed);
                at = p;
            }
        }
    }
    // Numbered over everything, a little up and right of where it comes
    // down.
    let s = text_scale(canvas.width());
    let every = starts.len().div_ceil(MOST_NUMBERS).max(1);
    for (k, p) in starts.iter().enumerate().filter(|(k, _)| k % every == 0) {
        let q = frame.screen(*p);
        #[allow(clippy::cast_possible_truncation)]
        let (x, y) = (q.x as i64 + 2 * s, q.y as i64 - 8 * s);
        let total = starts.len().max(1);
        #[allow(clippy::cast_precision_loss)]
        let color = order_color(k as f64 / total as f64);
        let text = (k + 1).to_string();
        canvas.rect(
            x - s,
            y - s,
            font::width(&text, s) + 2 * s,
            9 * s,
            BACKGROUND,
        );
        font::draw(canvas, &text, (x, y), s, color);
    }
}

/// The grain's arrows, each a line along the grain as the picture sees it
/// with a head at both ends, a twelfth of the picture wide, in the legend's
/// ink and over everything, named: at its place, or at the drawing's top
/// left.
fn draw_arrows(canvas: &mut Canvas, frame: &Frame, arrows: &[(Option<DVec3>, DVec2)], thin: u32) {
    let half = f64::from(canvas.width()) / 24.0;
    let s = text_scale(canvas.width());
    let pen = Pen {
        color: INK,
        width: 2 * thin,
        hidden: None,
        dash: None,
    };
    let screen = |p: DVec2| Screen {
        x: p.x,
        y: p.y,
        z: f64::NEG_INFINITY,
    };
    for &(at, grain) in arrows {
        // Which way the grain runs on the picture, down being +y there.
        let g = grain.extend(0.0);
        let on = DVec2::new(g.dot(frame.camera.r), -g.dot(frame.camera.u));
        if on.length() < 0.2 {
            // Seen nearly end on: no line to draw.
            continue;
        }
        let way = on.normalize();
        let middle = match at {
            Some(p) => {
                let q = frame.screen(p);
                DVec2::new(q.x, q.y)
            }
            None => DVec2::splat(frame.margin + half + 4.0),
        };
        let (a, b) = (middle - way * half, middle + way * half);
        canvas.line(screen(a), screen(b), pen, 0.0);
        // A head at each end, each stroke two fifths of half the line.
        let side = way.perp();
        for (tip, back) in [(a, way), (b, -way)] {
            for turn in [side, -side] {
                let end = tip + (back * 0.8 + turn * 0.6) * (half * 0.4);
                canvas.line(screen(tip), screen(end), pen, 0.0);
            }
        }
        // Its name under it, clear of its lower end and that end's head.
        #[allow(clippy::cast_possible_truncation)]
        let (x, y) = (
            middle.x as i64 - font::width("grain", s) / 2,
            (a.y.max(b.y) + half * 0.3) as i64 + 4 * s,
        );
        font::draw(canvas, "grain", (x, y), s, INK);
    }
}

/// The legend under the drawing: what it is of, a scale bar, and what each
/// colour shown means.
fn draw_legend(canvas: &mut Canvas, frame: &Frame, scene: &Scene<'_>, options: &Options) {
    let width = canvas.width();
    let s = text_scale(width);
    let height = legend_height_of(width, more_rows(scene, options));
    let top = i64::from(canvas.height() - height);
    canvas.rect(0, top, i64::from(width), i64::from(height), STRIP);
    let row = 13 * s;
    let left = 6 * s;
    let caption = format!("{} - {}", scene.caption, options.view.name(options.below));
    font::draw(canvas, &caption, (left, top + 3 * s), s, INK);
    draw_scale_bar(canvas, frame, (top + 3 * s, s));

    let swatch = |canvas: &mut Canvas, x: i64, y: i64, color: Rgb, name: &str| {
        canvas.rect(x, y + s, 7 * s, 5 * s, color);
        font::draw(canvas, name, (x + 10 * s, y), s, INK) + 6 * s
    };
    let mut y = top + 3 * s + row;
    let grained = scene.grain.filter(|_| options.color_by == ColorBy::Grain);
    if options.shown.paths {
        let mut x = left;
        match (options.color_by, grained) {
            (ColorBy::Order, _) => {
                for (color, name) in [
                    (FIRST, "cut first"),
                    (order_color(0.5), "then"),
                    (
                        LAST,
                        "cut last: numbered where the tool comes down, in turn",
                    ),
                    (UNREAD, "tool up, rapids dashed"),
                ] {
                    x = swatch(canvas, x, y, color, name);
                }
            }
            (_, Some(_)) => {
                for (color, name) in [
                    (WITH, "with the grain"),
                    (NEITHER, "neither"),
                    (AGAINST, "against: climbing narrow, conventional wide"),
                    (UNREAD, "not cutting"),
                ] {
                    x = swatch(canvas, x, y, color, name);
                }
            }
            (_, None) => {
                for (color, name) in ROLES {
                    x = swatch(canvas, x, y, color, name);
                }
            }
        }
        y += row;
    }
    let mut x = left;
    if options.shown.stock {
        x = swatch(canvas, x, y, MATERIAL, "stock as cut");
        x = swatch(canvas, x, y, LEFTOVER_HIGH, "left over the part");
        x = swatch(canvas, x, y, GOUGE, "cut into the part");
    }
    if options.shown.part {
        x = swatch(canvas, x, y, PART, "part");
    }
    if options.shown.outline {
        x = swatch(canvas, x, y, OUTLINE, "stock box");
    }
    if options.shown.fixtures && !scene.fixtures.is_empty() {
        x = swatch(canvas, x, y, FIXTURE, "fixture, its clearance");
    }
    if options.shown.fixtures && scene.pins.is_some() {
        swatch(canvas, x, y, FIXTURE, "dowel pins, the line turned about");
    }
    if let Some(g) = grained.filter(|_| options.shown.paths) {
        for (name, f, eased, ways) in &g.figures {
            y += row;
            font::draw(canvas, &grain_line(name, f), (left, y), s, INK);
            if let Some(w) = ways {
                y += row;
                font::draw(canvas, &ways_line(name, w), (left, y), s, INK);
            }
            if let Some(e) = eased {
                y += row;
                font::draw(canvas, &eased_line(name, e), (left, y), s, INK);
            }
        }
        for (name, w) in &g.walls {
            y += row;
            font::draw(canvas, &walls_line(name, w), (left, y), s, INK);
        }
    }
}

/// What reading operation `name`'s closed passes round walls against the
/// grain came to, `w`, as the legend says it.
fn walls_line(name: &str, w: &WallCount) -> String {
    let room = if w.no_room > 0 {
        format!(", {} with no room past the corner", w.no_room)
    } else {
        String::new()
    };
    format!(
        "{name}: {} closed {} started where most along the grain, {} of {} outside corners weak, {} of them cut first{room}",
        w.passes,
        if w.passes == 1 { "pass" } else { "passes" },
        w.weak,
        w.corners,
        w.first
    )
}

/// What operation `name` comes to by the grain, `f`, as the legend says it.
fn grain_line(name: &str, f: &GrainFigures) -> String {
    let share = |v: f64| {
        if f.in_material > 0.0 {
            format!("{v:.0} mm ({:.0}%)", 100.0 * v / f.in_material)
        } else {
            format!("{v:.0} mm")
        }
    };
    format!(
        "{name}: cutting {:.0} mm: with {}, neither {}, against {}, of it \
         conventional {:.0} mm, climbing {:.0} mm, across {:.0} mm",
        f.in_material,
        share(f.with),
        share(f.neutral),
        share(f.against),
        f.conventional,
        f.climbing,
        f.across
    )
}

/// What turning operation `name` to climb against the grain did, `w`, as
/// the legend says it: what it turned, and how much of what it cut
/// conventional against the grain is still so.
fn ways_line(name: &str, w: &Ways) -> String {
    format!(
        "{name}: turned {} rings and {} passes, cut {:.0} mm backwards in {} stretches, {:.0} of {:.0} mm conventional against left",
        w.rings, w.passes, w.length, w.stretches, w.left, w.conventional
    )
}

/// What easing operation `name`'s feeds against the grain did, `e`, as the
/// legend says it: how far of the against is cut slower, the feeds there,
/// and how far the floor held.
fn eased_line(name: &str, e: &Eased) -> String {
    let floor = if e.floor {
        format!("the thinnest chip held {:.0} mm faster", e.held)
    } else {
        "no floor (flutes or speed not given)".to_string()
    };
    format!(
        "{name}: eased {:.0} of {:.0} mm against (marked white down the middle), feed there {:.0} asked, {:.0} by the share, {:.0} eased, mm/min on average, {floor}",
        e.eased, e.against, e.mean.asked, e.mean.share, e.mean.eased
    )
}

/// A bar of a round number of millimetres, about a sixth of the picture
/// wide, at its right of row `y`, its words at legend scale `s`.
fn draw_scale_bar(canvas: &mut Canvas, frame: &Frame, (y, s): (i64, i64)) {
    let want = f64::from(canvas.width()) / 6.0 / frame.scale;
    // The largest of 1, 2 and 5 times a power of ten no longer than wanted,
    // found by multiplying, so it is the same on every computer: from a
    // micrometre to a hundred kilometres, whatever is wanted.
    let mut unit = 1.0e-3;
    for _ in 0..11 {
        if unit * 10.0 > want {
            break;
        }
        unit *= 10.0;
    }
    let length = [5.0, 2.0, 1.0]
        .into_iter()
        .map(|k| k * unit)
        .find(|l| *l <= want)
        .unwrap_or(unit);
    // A bar of pixels, within the picture.
    #[allow(clippy::cast_possible_truncation)]
    let pixels = (length * frame.scale).round() as i64;
    let label = if length >= 1.0 {
        format!("{length:.0} mm")
    } else {
        format!("{length} mm")
    };
    let right = i64::from(canvas.width()) - 6 * s;
    let words = font::width(&label, s);
    let bar_right = right - words - 6 * s;
    let bar_left = bar_right - pixels;
    canvas.rect(bar_left, y + 3 * s, pixels, 2 * s, INK);
    canvas.rect(bar_left, y, s, 7 * s, INK);
    canvas.rect(bar_right - s, y, s, 7 * s, INK);
    font::draw(canvas, &label, (right - words, y), s, INK);
}

/// `canvas` as a PNG file's bytes.
pub fn png(canvas: &Canvas) -> Result<Vec<u8>, png::EncodingError> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, canvas.width(), canvas.height());
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&canvas.bytes())?;
        writer.finish()?;
    }
    Ok(out)
}
