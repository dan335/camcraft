//! The models a job machines, as shapes, and the blocks of material its
//! layouts hold ([`super::Layout`]).

use camcraft_geom::turn::Turn;
use glam::{DAffine3, DMat3, DQuat, DVec3, EulerRot};
use serde::{Deserialize, Serialize};

use std::collections::BTreeMap;

use super::Material;
use super::{Along, Snap};
use super::{is_default, starting};
use crate::job::orientation::Orientation;
use crate::job::stand::{Corner, Direction};

/// Units for a file that does not say, as an STL does not.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LengthUnit {
    /// Millimetres.
    #[default]
    Mm,
    /// Inches.
    Inch,
}

impl LengthUnit {
    /// How many millimetres one is.
    pub fn millimetres(self) -> f64 {
        match self {
            Self::Mm => 1.0,
            Self::Inch => camcraft_geom::MM_PER_INCH,
        }
    }

    /// Millimetres: what a job that does not say is in.
    pub(super) fn mm() -> Self {
        Self::Mm
    }

    // Serde's `skip_serializing_if` hands the field by reference.
    #[allow(clippy::trivially_copy_pass_by_ref)]
    pub(super) fn is_mm(&self) -> bool {
        *self == Self::Mm
    }
}

/// One model: a design file, or a box the job itself describes. It is a
/// shape alone and stands nowhere: each layout it is a part of places it
/// ([`super::LayoutPart`]). How its file is read is its own: the units of an
/// STL, and a turn and a scale about the file's origin for a file drawn
/// another way up or at another size ([`ModelDef::matrix`]), which every
/// layout then places as if the file had been drawn so.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModelDef {
    /// Name, unique in the job; layouts, stocks, setups and fixtures refer
    /// to it by this.
    pub name: String,
    /// The file, relative to the job file's folder, with `/` between folders. An
    /// absolute path is allowed. Empty for a box, which has no file: a model
    /// has a file or is a box, never both and never neither.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub path: String,
    /// A box this long in X, Y and Z, millimetres, in place of a file: its
    /// corner of least X, Y and Z at the origin, before a part's transform. A board
    /// to be flattened or cut to size needs no drawing made elsewhere.
    #[serde(default, rename = "box", skip_serializing_if = "Option::is_none")]
    pub box_size: Option<[f64; 3]>,
    /// A solid the job makes in place of a file, other than a box: a
    /// cylinder, a tube, a cone, a sphere, a dome or a wedge, in millimetres
    /// ([decision 0102](../../../docs/decisions/0102-shapes-a-job-makes.md)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
    /// Which body of its file it is, counted from one in the file's order of
    /// bodies, where the file holds several parts and this model is one of
    /// them; `None` for the whole file. Its points stay where the file puts
    /// them, so the whole file and its parts agree in place. Only a STEP file
    /// has bodies: an STL or a box takes none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<u32>,
    /// What an STL's numbers mean. Required for STL, which does not say; never
    /// guessed. STEP carries its own units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<LengthUnit>,
    /// Turns about X, then Y, then Z, in degrees, about the file's origin, after
    /// its units: for a file drawn another way up. Nothing where it is not
    /// turned.
    #[serde(default, skip_serializing_if = "is_default")]
    pub rotation: [f64; 3],
    /// How much larger than its file says, the same every way, after its
    /// units: more than zero, so never mirrored. One where it is as drawn.
    #[serde(default = "unscaled", skip_serializing_if = "is_unscaled")]
    pub scale: f64,
    /// Which point of it is its origin: the point a layout's position puts
    /// where it says, and its rotation turns about. `None`, as a job that
    /// leaves it out means, where its file has it. Set, the model is moved
    /// so that point is at 0, 0, 0, after its rotation and scale
    /// ([`ModelDef::own`], [decision 0117]).
    ///
    /// [decision 0117]: ../../../docs/decisions/0117-a-models-origin.md
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<OwnOrigin>,
    /// Settings worked out from formulas, each by its place (`"box.2" =
    /// "board_thickness"`), as an operation's are
    /// ([`Operation::expressions`](super::Operation::expressions)).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub expressions: BTreeMap<String, String>,
}

/// Which point of a model is its origin, where it is not its file's
/// ([decision 0117](../../../docs/decisions/0117-a-models-origin.md)): in the
/// words a setup's work zero uses for a point of a box and a point picked.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "kebab-case")]
pub enum OwnOrigin {
    /// A point of the model's own box, as the model stands after its
    /// rotation and scale: a corner, the middle of an edge or a face, or its
    /// centre. It stays that point however the model is turned, and when its
    /// file changes.
    BoxPoint {
        /// Where along X.
        x: Along,
        /// Where along Y.
        y: Along,
        /// Where along Z.
        z: Along,
    },
    /// A point picked on the model: a corner.
    Point {
        /// Which point of the feature it is.
        snap: Snap,
        /// The vertex's number in the model's topology when it was picked.
        index: u32,
        /// The point, in its file's coordinates, millimetres, as every
        /// pick's point is, so it follows the model's turn and scale.
        at: [f64; 3],
    },
}

impl OwnOrigin {
    /// The front-left corner on the bottom of the model's box.
    pub fn corner() -> Self {
        OwnOrigin::BoxPoint {
            x: Along::Min,
            y: Along::Min,
            z: Along::Min,
        }
    }
}

/// A solid a job makes in place of a file, every size in millimetres. A
/// round one stands on Z0 about the Z axis; a wedge stands as a box does,
/// its corner of least X, Y and Z at the origin. Its faces are exact, as a
/// STEP file's are ([`camcraft_geom::shapes`]).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "kebab-case")]
pub enum Shape {
    /// A round post.
    Cylinder {
        /// How wide across.
        diameter: f64,
        /// How high.
        height: f64,
    },
    /// A round post with a round hole down its middle.
    Tube {
        /// How wide across outside.
        outer: f64,
        /// How wide across its hole: less than `outer`.
        inner: f64,
        /// How high.
        height: f64,
    },
    /// A round post narrowing upwards, to a point where `top` is nothing.
    Cone {
        /// How wide across at its foot.
        bottom: f64,
        /// How wide across at its top: nothing for a point, never more than
        /// `bottom`, which a tool from above could not cut under.
        top: f64,
        /// How high.
        height: f64,
    },
    /// A ball.
    Sphere {
        /// How wide across.
        diameter: f64,
    },
    /// Half a ball, on its flat side.
    Dome {
        /// How wide across.
        diameter: f64,
    },
    /// A block whose top slopes from its full height at X0 down to nothing
    /// at its far end.
    Wedge {
        /// How long along X.
        length: f64,
        /// How wide along Y.
        width: f64,
        /// How high at X0.
        height: f64,
    },
}

impl Shape {
    /// What it is, as the job file names it and a person says it.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Cylinder { .. } => "cylinder",
            Self::Tube { .. } => "tube",
            Self::Cone { .. } => "cone",
            Self::Sphere { .. } => "sphere",
            Self::Dome { .. } => "dome",
            Self::Wedge { .. } => "wedge",
        }
    }

    /// Each of its sizes by its key, in millimetres, in the job file's order.
    pub fn sizes(&self) -> Vec<(&'static str, f64)> {
        match *self {
            Self::Cylinder { diameter, height } => vec![("diameter", diameter), ("height", height)],
            Self::Tube {
                outer,
                inner,
                height,
            } => vec![("outer", outer), ("inner", inner), ("height", height)],
            Self::Cone {
                bottom,
                top,
                height,
            } => vec![("bottom", bottom), ("top", top), ("height", height)],
            Self::Sphere { diameter } | Self::Dome { diameter } => vec![("diameter", diameter)],
            Self::Wedge {
                length,
                width,
                height,
            } => vec![("length", length), ("width", width), ("height", height)],
        }
    }

    /// Its size by `key`, to be changed.
    pub fn size_mut(&mut self, key: &str) -> Option<&mut f64> {
        match (self, key) {
            (
                Self::Cylinder { diameter: v, .. }
                | Self::Sphere { diameter: v }
                | Self::Dome { diameter: v },
                "diameter",
            )
            | (Self::Tube { outer: v, .. }, "outer")
            | (Self::Tube { inner: v, .. }, "inner")
            | (Self::Cone { bottom: v, .. }, "bottom")
            | (Self::Cone { top: v, .. }, "top")
            | (Self::Wedge { length: v, .. }, "length")
            | (Self::Wedge { width: v, .. }, "width")
            | (
                Self::Cylinder { height: v, .. }
                | Self::Tube { height: v, .. }
                | Self::Cone { height: v, .. }
                | Self::Wedge { height: v, .. },
                "height",
            ) => Some(v),
            _ => None,
        }
    }

    /// One of each kind, of the sizes a new model is made at, in the order a
    /// menu lists them.
    pub const ALL: [Self; 6] = Self::all_of(
        starting::CYLINDER.mm,
        starting::TUBE.mm,
        starting::CONE.mm,
        starting::SPHERE.mm,
        starting::DOME.mm,
        starting::WEDGE.mm,
    );

    /// One of each kind, as [`Shape::ALL`], of the sizes a new model is made
    /// at in a job in `unit`: round inches in a job in inches
    /// ([`starting`]).
    pub fn all_in(unit: LengthUnit) -> [Self; 6] {
        Self::all_of(
            starting::CYLINDER.of(unit),
            starting::TUBE.of(unit),
            starting::CONE.of(unit),
            starting::SPHERE.of(unit),
            starting::DOME.of(unit),
            starting::WEDGE.of(unit),
        )
    }

    /// A new one of its kind, of the size a new model is made at in a job in
    /// `unit` ([`Shape::all_in`]).
    pub fn starting(&self, unit: LengthUnit) -> Self {
        Self::all_in(unit)
            .into_iter()
            .find(|s| s.kind() == self.kind())
            .unwrap_or(*self)
    }

    const fn all_of(
        [diameter, height]: [f64; 2],
        [outer, inner, tube_height]: [f64; 3],
        [bottom, top, cone_height]: [f64; 3],
        sphere: f64,
        dome: f64,
        [length, width, wedge_height]: [f64; 3],
    ) -> [Self; 6] {
        [
            Self::Cylinder { diameter, height },
            Self::Tube {
                outer,
                inner,
                height: tube_height,
            },
            Self::Cone {
                bottom,
                top,
                height: cone_height,
            },
            Self::Sphere { diameter: sphere },
            Self::Dome { diameter: dome },
            Self::Wedge {
                length,
                width,
                height: wedge_height,
            },
        ]
    }

    /// What its size `key` may be: a cone's top nothing or more, any other
    /// more than nothing.
    pub fn range(&self, key: &str) -> super::entries::Range {
        use super::limits::model::{CONE_TOP, SHAPE};
        match self {
            Self::Cone { .. } if key == "top" => CONE_TOP,
            _ => SHAPE,
        }
    }

    /// What is wrong with its sizes, in words, if anything: each more than
    /// nothing, a cone's top nothing or more; a tube's hole narrower than
    /// it; a cone no wider at its top than at its foot.
    pub fn fault(&self) -> Option<String> {
        for (key, v) in self.sizes() {
            let point = matches!(self, Self::Cone { .. }) && key == "top";
            if !self.range(key).holds(v) {
                return Some(if point {
                    format!("has a cone top of {v}, which must be nothing or more")
                } else {
                    format!(
                        "has a {} {key} of {v}, which must be more than nothing",
                        self.kind()
                    )
                });
            }
        }
        match *self {
            Self::Tube { outer, inner, .. } if inner >= outer => Some(
                "is a tube whose inner diameter is not less than its outer diameter".to_string(),
            ),
            Self::Cone { bottom, top, .. } if top > bottom => Some(
                "is a cone wider at its top than at its foot, which a tool from above \
                 cannot cut under: turn it over with the model's rotation instead"
                    .to_string(),
            ),
            _ => None,
        }
    }
}

/// One: a model's scale where its file is read as drawn.
fn unscaled() -> f64 {
    1.0
}

// Serde's `skip_serializing_if` hands the field by reference.
#[allow(clippy::trivially_copy_pass_by_ref, clippy::float_cmp)]
fn is_unscaled(v: &f64) -> bool {
    *v == 1.0
}

impl ModelDef {
    /// Whether the job makes it, as a box or a shape, rather than reading a
    /// file.
    pub fn is_made(&self) -> bool {
        self.box_size.is_some() || self.shape.is_some()
    }

    /// Whether its file is an STL, by its name, as the reader is chosen.
    pub fn is_stl(&self) -> bool {
        std::path::Path::new(&self.path)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("stl"))
    }

    /// From its file's coordinates, in millimetres, to its own: scaled, then
    /// turned about X, then Y, then Z, about the file's origin, which stays
    /// where it is. A layout's part is placed from these ([`Transform`]), so
    /// the whole of where a part stands is the part's matrix times this.
    pub fn matrix(&self) -> DAffine3 {
        DAffine3::from_scale_rotation_translation(
            DVec3::splat(self.scale),
            turn_of(self.rotation),
            DVec3::ZERO,
        )
    }

    /// Whether it is read as its file has it: not turned, not scaled, its
    /// origin its file's.
    pub fn as_drawn(&self) -> bool {
        is_default(&self.rotation) && is_unscaled(&self.scale) && self.origin.is_none()
    }

    /// From its file's coordinates, in millimetres, to its own: turned and
    /// scaled ([`ModelDef::matrix`]), then moved so its origin is at 0, 0, 0
    /// where it sets one. `points` are its file's points, for an origin on
    /// its box. `None` where it is read as its file has it
    /// ([`ModelDef::as_drawn`]), so nothing is multiplied by it. Everything
    /// that places a model from its file places it by this: a part is
    /// placed by its transform's matrix times this.
    pub fn own(&self, points: &[DVec3]) -> Option<DAffine3> {
        if self.as_drawn() {
            return None;
        }
        let turned = self.matrix();
        let origin = match self.origin {
            None => return Some(turned),
            Some(OwnOrigin::Point { at, .. }) => turned.transform_point3(DVec3::from_array(at)),
            Some(OwnOrigin::BoxPoint { x, y, z }) => {
                let mut placed = points.iter().map(|&p| turned.transform_point3(p));
                // No points: nothing to put anywhere.
                let Some(first) = placed.next() else {
                    return Some(turned);
                };
                let (lo, hi) = placed.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p)));
                DVec3::new(x.pick(lo.x, hi.x), y.pick(lo.y, hi.y), z.pick(lo.z, hi.z))
            }
        };
        Some(DAffine3::from_translation(-origin) * turned)
    }
}

/// Turns about X, then Y, then Z, in degrees, as one turn.
fn turn_of(rotation: [f64; 3]) -> DQuat {
    let [x, y, z] = rotation.map(f64::to_radians);
    DQuat::from_rotation_z(z) * DQuat::from_rotation_y(y) * DQuat::from_rotation_x(x)
}

/// Where a part sits in its layout: its model's points, as the model reads
/// its file ([`ModelDef::matrix`]), scaled, then turned, then moved: on top
/// of the model's own turn and scale. Everything past loading sees the part
/// where this puts it; only picks keep the file's coordinates, so they move
/// with it. A model that is a fixture has one of its own, on the bed.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[serde(default)]
pub struct Transform {
    /// Where the model's origin, the file's, goes, millimetres.
    pub position: [f64; 3],
    /// Turns about the layout's X, then Y, then Z, in degrees, about the
    /// model's origin.
    pub rotation: [f64; 3],
    /// How much larger along the model's X, Y and Z. Never mirrored: a scale
    /// must be more than zero.
    pub scale: [f64; 3],
}

impl Default for Transform {
    /// Where the file put it.
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            rotation: [0.0; 3],
            scale: [1.0; 3],
        }
    }
}

impl Transform {
    /// From the model's coordinates to the layout's: the file's, where the
    /// model is read as drawn.
    pub fn matrix(&self) -> DAffine3 {
        DAffine3::from_scale_rotation_translation(
            DVec3::from_array(self.scale),
            self.turn(),
            DVec3::from_array(self.position),
        )
    }

    /// Its rotation, as one turn.
    fn turn(&self) -> DQuat {
        turn_of(self.rotation)
    }

    /// The same, then turned the way `orientation` sits: where this put
    /// something, as a setup of that way up has it. Its scale is as it was;
    /// its position and angles are worked out, so a point it places may
    /// differ from the point turned in the last bits of a number.
    pub fn turned(&self, orientation: Orientation) -> Self {
        let [x, y, z] = [orientation.x, orientation.y(), orientation.z].map(|a| a.vector());
        // The axes are the rows of the turn, as `Orientation::apply` takes
        // a point's part along each.
        let rows = DMat3::from_cols(x, y, z).transpose();
        let turn = DQuat::from_mat3(&rows) * self.turn();
        let (rz, ry, rx) = turn.to_euler(EulerRot::ZYX);
        Self {
            position: orientation
                .apply(DVec3::from_array(self.position))
                .to_array(),
            rotation: [rx, ry, rz].map(f64::to_degrees),
            scale: self.scale,
        }
    }
}

/// One block of material.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct StockDef {
    /// Name, unique in the job; setups refer to it by this.
    pub name: String,
    /// What it is made of, where it says: the chip reading takes a stock that
    /// does not to be hardwood, and says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<Material>,
    /// Settings of its shape worked out from formulas, each by its place
    /// (`"size.2" = "stock_height"`), as an operation's are
    /// ([`Operation::expressions`](super::Operation::expressions)). Not its
    /// material's: a material's format is its library's too.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub expressions: BTreeMap<String, String>,
    /// Its shape.
    #[serde(flatten)]
    pub spec: StockSpec,
}

/// The shape of a block, in model coordinates, millimetres.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum StockSpec {
    /// A box around models, grown by a margin.
    AroundModels {
        /// The models it is around, by name, each a part of its layout. Empty
        /// means every part of its layout.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        models: Vec<String>,
        /// Extra material each side in X and Y, and on top in Z.
        #[serde(default)]
        margin: [f64; 3],
        /// Extra material under the models.
        ///
        /// Zero by default: for a part cut from the top only, material below the
        /// model is the part of the block the cutter never reaches.
        #[serde(default, skip_serializing_if = "is_default")]
        below: f64,
    },
    /// A box of a fixed size, placed against models.
    FixedBox(FixedBox),
    /// A sheet of a fixed size where it is, which arranges on itself the
    /// parts of its layout that name it.
    Arranged(Arranged),
}

impl Default for StockSpec {
    /// Around its layout's parts, 2 mm larger each way but below. Not what
    /// the app starts a new stock at, which is [`StockSpec::starting`].
    fn default() -> Self {
        StockSpec::AroundModels {
            models: Vec::new(),
            margin: [2.0, 2.0, 2.0],
            below: 0.0,
        }
    }
}

impl StockSpec {
    /// A stock as the app starts one, in a job in `unit`: round its
    /// layout's parts, with the margins [`super::starting::STOCK_MARGIN`]
    /// gives, room for clamps beside it and a skim off its top.
    pub fn starting(unit: LengthUnit) -> Self {
        StockSpec::AroundModels {
            models: Vec::new(),
            margin: super::starting::STOCK_MARGIN.of(unit),
            below: 0.0,
        }
    }

    /// The models it names, by name, in order: those a box is around or
    /// placed against, where empty means every part of its layout. A sheet
    /// names none: its parts name it.
    pub fn models(&self) -> Vec<&str> {
        match self {
            StockSpec::AroundModels { models, .. }
            | StockSpec::FixedBox(FixedBox { models, .. }) => {
                models.iter().map(String::as_str).collect()
            }
            StockSpec::Arranged(_) => Vec::new(),
        }
    }

    /// Name model `to` wherever it names model `from`, for when a model is
    /// renamed.
    pub fn rename_model(&mut self, from: &str, to: &str) {
        for n in self.names_mut().filter(|n| *n == from) {
            *n = to.to_string();
        }
    }

    /// Stop naming model `name`, for when it is no longer a part of its
    /// layout: a box placed against it no longer is, and is placed against
    /// the rest it names, or, naming none, every part of its layout. Whether
    /// it named it.
    pub fn remove_model(&mut self, name: &str) -> bool {
        match self.models_mut() {
            Some(models) => {
                let before = models.len();
                models.retain(|m| m != name);
                models.len() != before
            }
            None => false,
        }
    }

    /// Name model `copy` too wherever it names model `of`, after the names it
    /// has: for a copy of a part, made with it.
    pub fn copy_model(&mut self, of: &str, copy: &str) {
        if let Some(models) = self.models_mut()
            && models.iter().any(|m| m == of)
        {
            models.push(copy.to_string());
        }
    }

    /// The models it names, to change: none for a sheet, which names none.
    pub fn models_mut(&mut self) -> Option<&mut Vec<String>> {
        match self {
            StockSpec::AroundModels { models, .. }
            | StockSpec::FixedBox(FixedBox { models, .. }) => Some(models),
            StockSpec::Arranged(_) => None,
        }
    }

    /// Every name it holds, to change.
    fn names_mut(&mut self) -> impl Iterator<Item = &mut String> + '_ {
        self.models_mut().into_iter().flatten()
    }
}

/// A sheet of material of a fixed size, at a corner of its own, that arranges
/// on itself the parts of its layout that name it
/// ([`LayoutPart::sheet`](super::LayoutPart::sheet)): where each stands is
/// worked out from their shapes and these settings, and is never written
/// down ([`crate::arrange::arrange`]).
///
/// Left out of its file, the corner is the origin, parts are kept 10 mm apart
/// and 10 mm in from the edge, may be turned by quarter turns, are packed from
/// the front-left corner along X, and stand on the sheet's bottom face. Its
/// size has no default: a sheet is the size it is bought at.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Arranged {
    /// Its size along X, Y and Z: its length, its width and its thickness.
    pub size: [f64; 3],
    /// Its corner at the front, left and bottom, in model coordinates,
    /// wherever the models are.
    #[serde(default, skip_serializing_if = "is_default")]
    pub corner: [f64; 3],
    /// The least distance between two parts, seen from above.
    #[serde(default = "default_spacing")]
    pub spacing: f64,
    /// The least distance between a part and the sheet's edge, seen from
    /// above.
    #[serde(default = "default_border")]
    pub border: f64,
    /// The turns about Z each part may be laid at.
    #[serde(default)]
    pub rotation: Rotation,
    /// The corner packing starts from.
    #[serde(default)]
    pub from: Corner,
    /// The axis the sheet is used up along.
    #[serde(default)]
    pub along: Direction,
    /// Which face of the sheet the parts stand on.
    #[serde(default)]
    pub seat: Seat,
}

fn default_spacing() -> f64 {
    10.0
}

fn default_border() -> f64 {
    10.0
}

impl Arranged {
    /// A sheet of `size` at the origin, with no parts, every other setting as
    /// a file that leaves it out has it.
    pub fn new(size: [f64; 3]) -> Self {
        Self {
            size,
            corner: [0.0; 3],
            spacing: default_spacing(),
            border: default_border(),
            rotation: Rotation::default(),
            from: Corner::default(),
            along: Direction::default(),
            seat: Seat::default(),
        }
    }

    /// A sheet of `size` as the app starts one in a job in `unit`: as
    /// [`Arranged::new`], its parts' spacing and border in round inches in
    /// a job in inches ([`super::starting`]).
    pub fn starting(size: [f64; 3], unit: LengthUnit) -> Self {
        Self {
            spacing: super::starting::SHEET_SPACING.of(unit),
            border: super::starting::SHEET_BORDER.of(unit),
            ..Self::new(size)
        }
    }
}

/// The most copies of one part a sheet lays.
///
/// Copies are laid one at a time, each searched for across the sheet, so the
/// time grows faster than how many there are. Measured in a release build on
/// four threads (`arrange::tests::copies_benchmark`, a 2440 by 1220 sheet):
/// 1000 copies of a small block, a disc or an L are laid in under 1 s at
/// quarter turns and in under 6 s at a 15° step, the slowest an L 3 apart;
/// 2000 take up to 13 s and 5000 up to 34 s. An arrangement follows every
/// edit in the app, so a few seconds is the most it may take. Such a sheet
/// holds fewer than 1000 of anything 60 mm square 10 apart (it held 799 of a
/// 60 by 40 block), so a part asked for more is a part far smaller than a
/// router's work, or a slip, and is refused rather than laid for a minute.
pub const MOST_COPIES: u32 = 1000;

pub(super) fn one() -> u32 {
    1
}

// Serde's `skip_serializing_if` hands the field by reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
pub(super) fn is_one(n: &u32) -> bool {
    *n == 1
}

/// Which face of its sheet a part stands on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Seat {
    /// Its lowest point on the sheet's bottom face: the part is inside the
    /// sheet, to be cut out of it.
    #[default]
    Bottom,
    /// Its highest point on the sheet's top face: the part is cut down from
    /// the sheet's top.
    Top,
}

/// The turns about Z a sheet's parts may be laid at.
///
/// In a job file, a name, `"none"`, `"half-turn"` or `"quarter-turns"`, or a
/// table, `{ step = 15.0 }`, for every whole number of a step in degrees.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Rotation {
    /// As it stands only.
    None,
    /// As it stands, or turned half round.
    HalfTurn,
    /// By any number of quarter turns.
    #[default]
    QuarterTurns,
    /// By any whole number of this many degrees, from one to 180.
    Step(f64),
}

impl Rotation {
    /// Every turn it allows, the turn of none first and the rest in the order
    /// they go round; `None` for a step outside its range
    /// ([`super::limits::stock::STEP`]).
    pub fn turns(&self) -> Option<Vec<Turn>> {
        let degrees: Vec<f64> = match *self {
            Rotation::None => vec![0.0],
            Rotation::HalfTurn => vec![0.0, 180.0],
            Rotation::QuarterTurns => vec![0.0, 90.0, 180.0, 270.0],
            Rotation::Step(step) => {
                if !super::limits::stock::STEP.holds(step) {
                    return None;
                }
                // A whole turn is the turn of none again; a step that goes
                // into it a whole number of times rounds just short of it, or
                // just past.
                (0..360_u32)
                    .map(|k| f64::from(k) * step)
                    .take_while(|d| *d < 360.0 - 1e-9)
                    .collect()
            }
        };
        degrees.into_iter().map(Turn::from_degrees).collect()
    }

    /// Its name as a job file writes it, and for a step, the step.
    fn named(&self) -> (&'static str, Option<f64>) {
        match *self {
            Rotation::None => ("none", None),
            Rotation::HalfTurn => ("half-turn", None),
            Rotation::QuarterTurns => ("quarter-turns", None),
            Rotation::Step(step) => ("step", Some(step)),
        }
    }
}

impl Serialize for Rotation {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap as _;
        match self.named() {
            (name, None) => s.serialize_str(name),
            (name, Some(step)) => {
                let mut map = s.serialize_map(Some(1))?;
                map.serialize_entry(name, &step)?;
                map.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for Rotation {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(RotationVisitor)
    }
}

/// Reads a [`Rotation`]: a name, or a table holding a step.
struct RotationVisitor;

impl<'de> serde::de::Visitor<'de> for RotationVisitor {
    type Value = Rotation;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("\"none\", \"half-turn\", \"quarter-turns\" or { step = degrees }")
    }

    fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Rotation, E> {
        match v {
            "none" => Ok(Rotation::None),
            "half-turn" => Ok(Rotation::HalfTurn),
            "quarter-turns" => Ok(Rotation::QuarterTurns),
            other => Err(E::unknown_variant(
                other,
                &["none", "half-turn", "quarter-turns"],
            )),
        }
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Rotation, A::Error> {
        use serde::de::Error as _;
        let mut step = None;
        while let Some(key) = map.next_key::<String>()? {
            if key != "step" {
                return Err(A::Error::unknown_field(&key, &["step"]));
            }
            if step.is_some() {
                return Err(A::Error::duplicate_field("step"));
            }
            step = Some(map.next_value::<f64>()?);
        }
        step.map(Rotation::Step)
            .ok_or_else(|| A::Error::missing_field("step"))
    }
}

/// A block of a fixed size, as a board bought to size is: on each axis it is
/// placed against the box of its layout's parts, or of those it names, so it
/// follows them when they move.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(from = "FixedBoxFile", into = "FixedBoxFile")]
pub struct FixedBox {
    /// Its size along X, Y and Z.
    pub size: [f64; 3],
    /// The models it is placed against, by name, each a part of its layout.
    /// Empty means every part of its layout.
    pub models: Vec<String>,
    /// Where it sits on X, Y and Z.
    pub place: [Place; 3],
}

impl FixedBox {
    /// A block of `size`, centred on the models in X and Y with its bottom
    /// flush with theirs, so the models sit on the bed and what is spare is
    /// above them: where a new one goes.
    pub fn centred(size: [f64; 3]) -> Self {
        Self {
            size,
            models: Vec::new(),
            place: [
                Place::Center {},
                Place::Center {},
                Place::Min { offset: 0.0 },
            ],
        }
    }

    /// A block of `size` with its low corner at `corner`, wherever the models are.
    pub fn at(corner: [f64; 3], size: [f64; 3]) -> Self {
        Self {
            size,
            models: Vec::new(),
            place: corner.map(|coordinate| Place::At { coordinate }),
        }
    }

    /// Whether it is placed against models, rather than only at a corner.
    pub fn placed(&self) -> bool {
        !self.models.is_empty() || self.place.iter().any(|p| !matches!(p, Place::At { .. }))
    }
}

/// Where a fixed box sits along one axis, against the models' box.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[serde(tag = "from", rename_all = "kebab-case")]
pub enum Place {
    /// Centred on the models.
    Center {},
    /// Its low side (left, front or bottom) `offset` beyond the models'.
    Min {
        /// How far beyond; less than zero is inside.
        offset: f64,
    },
    /// Its high side (right, back or top) `offset` beyond the models'.
    Max {
        /// How far beyond; less than zero is inside.
        offset: f64,
    },
    /// Its low side at a coordinate, wherever the models are.
    At {
        /// The model coordinate.
        coordinate: f64,
    },
}

impl Place {
    /// Where a block `size` long goes, against the models' `lo..hi`: its low end.
    pub fn low(self, lo: f64, hi: f64, size: f64) -> f64 {
        match self {
            Place::Center {} => (lo + hi - size) * 0.5,
            Place::Min { offset } => lo - offset,
            Place::Max { offset } => hi + offset - size,
            Place::At { coordinate } => coordinate,
        }
    }

    /// Its offset or coordinate; none when centred.
    pub fn value(self) -> Option<f64> {
        match self {
            Place::Center {} => None,
            Place::Min { offset } | Place::Max { offset } => Some(offset),
            Place::At { coordinate } => Some(coordinate),
        }
    }
}

/// A fixed box as its file holds it: a place on each axis.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FixedBoxFile {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    models: Vec<String>,
    size: [f64; 3],
    x: Place,
    y: Place,
    z: Place,
}

impl From<FixedBoxFile> for FixedBox {
    fn from(f: FixedBoxFile) -> Self {
        Self {
            size: f.size,
            models: f.models,
            place: [f.x, f.y, f.z],
        }
    }
}

impl From<FixedBox> for FixedBoxFile {
    fn from(b: FixedBox) -> Self {
        let [x, y, z] = b.place;
        Self {
            models: b.models,
            size: b.size,
            x,
            y,
            z,
        }
    }
}
