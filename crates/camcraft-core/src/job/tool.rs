//! A job's cutters: the physical tool, its speeds and feeds, and the checks that
//! it is one.

use serde::{Deserialize, Serialize};

use super::limits::tool as limits;
use super::{Grade, Material, MaterialKind, StockToLeave, is_default};
use crate::job::tool_shape::{Ball, Bullnose, Cone, Cutter, Flat, ToolError};

/// A cutter.
///
/// The engine cuts with `kind`, `diameter` and `corner`. Everything after them
/// describes the physical tool, as a tool library does, for the person setting
/// it up and, later, for holder collision in playback and the machine's tool
/// table. All of it is optional, so a job that names only the cutting geometry
/// is complete.
///
/// Its speeds and feeds are [`Preset`]s: named sets an operation copies from.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ToolSpec {
    /// Which tool of a tool library this is, where it is one: the same in the
    /// library and in every job that took it from there, however it is renamed
    /// or moved between folders, so the job's copy follows the library's tool
    /// in the app. It decides nothing that is cut or posted, and the engine and
    /// `camcraft job` never read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Its name in the library, where the job calls it something else, as it
    /// does the second of two library tools of one name: what a machine's
    /// tool table knows it by ([`super::TableTool::holds`]). Set as the job's
    /// copy follows its library; a tool of a library has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library_name: Option<String>,
    /// Shape.
    pub kind: ToolKind,
    /// Diameter in millimetres.
    pub diameter: f64,
    /// Corner radius, for a bullnose.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub corner: f64,
    /// Included angle in degrees, for a cone: 90 for a 90° V-bit. A thread
    /// mill's is its tooth's profile, 60° unless given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f64>,
    /// Diameter of a cone's flat tip; zero comes to a point.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tip_diameter: f64,
    /// The pitch a thread mill's tooth is ground for, in millimetres: what a
    /// thread cut with it rises a turn unless the operation says otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<f64>,
    /// Spindle speed.
    #[serde(default = "default_rpm")]
    pub rpm: u32,
    /// Description for the operator.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comment: String,
    /// Cutting edges.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flutes: Option<u32>,
    /// Length of the cutting edges, in millimetres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flute_length: Option<f64>,
    /// Length from the tip to where the shank reaches full diameter, in millimetres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shoulder_length: Option<f64>,
    /// Shank diameter, in millimetres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shank_diameter: Option<f64>,
    /// Overall length, in millimetres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overall_length: Option<f64>,
    /// Length out of the holder, tip to holder face, in millimetres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stickout: Option<f64>,
    /// What the cutter is made of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<ToolMaterial>,
    /// What its edges are coated with, where it says: recorded for the
    /// person, and read by nothing that sets a speed or a feed, as no source
    /// found gives speeds by coating ([decision 0083]).
    ///
    /// [decision 0083]: ../../../../docs/decisions/0083-metals.md
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coating: Option<Coating>,
    /// Whether its end cuts to its centre, so that it can go straight down
    /// into material: a centre-cutting end mill can; one whose end teeth stop
    /// short of the middle cannot, and breaks if it is made to. Left out, not
    /// said, and nothing is checked; said `false`, a run that plunges it into
    /// material fails (CC120, [decision 0083]).
    ///
    /// [decision 0083]: ../../../../docs/decisions/0083-metals.md
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub centre_cutting: Option<bool>,
    /// Maker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vendor: Option<String>,
    /// Maker's product code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    /// What holds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holder: Option<Holder>,
    /// Which way it turns.
    #[serde(default, skip_serializing_if = "is_default")]
    pub spindle: SpindleDirection,
    /// Coolant while it cuts.
    #[serde(default, skip_serializing_if = "is_default")]
    pub coolant: Coolant,
    /// Named speeds and feeds. A new operation gets the one for its stock's
    /// material, or the first where none says it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<Preset>,
}

/// Named speeds and feeds for a tool: "Roughing", "Finishing", "MDF", whatever
/// the person calls it. Nothing reads the name; an operation copies the values.
///
/// Every value is optional, and choosing a preset sets only the values it has,
/// so a "Finishing" preset can hold a stepover and stock to leave and keep the
/// operation's feeds.
///
/// A preset may say the material it is for: a new operation takes the
/// tool's preset for its stock's material ([decision 0083]).
///
/// [decision 0083]: ../../../../docs/decisions/0083-metals.md
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    /// What the person calls it.
    pub name: String,
    /// A note, e.g. where the numbers came from.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comment: String,
    /// The kind of material it is for, where it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<MaterialKind>,
    /// The grade of steel it is for, where it is for a steel and says: a
    /// preset for a steel that does not say is for mild steel, as a stock is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grade: Option<Grade>,
    /// Whether camcraft worked it out from the material, the tool and the
    /// machine rather than the person typing it in: its comment says from
    /// what. Changing a value makes it the person's.
    #[serde(default, skip_serializing_if = "is_default")]
    pub worked_out: bool,
    /// Spindle speed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpm: Option<u32>,
    /// Cutting feed, in mm/min.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed: Option<f64>,
    /// Plunge feed, in mm/min.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plunge_feed: Option<f64>,
    /// Ramp feed, in mm/min.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ramp_feed: Option<f64>,
    /// The steepest a ramp or helix goes down, in degrees from level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ramp_angle: Option<f64>,
    /// Depth of each slice, in millimetres, for strategies that slice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stepdown: Option<f64>,
    /// Distance between passes, in millimetres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stepover: Option<f64>,
    /// Material to leave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock_to_leave: Option<StockToLeave>,
}

impl Preset {
    /// Whether it and `other` are one preset as what is cut and posted reads
    /// them: the same in everything but what each is for (its material, grade
    /// and ramp angle, and whether camcraft worked it out), as
    /// [`ToolSpec::as_cut`] leaves them out.
    pub fn cuts_as(&self, other: &Self) -> bool {
        let Self {
            name,
            comment,
            material: _,
            grade: _,
            worked_out: _,
            rpm,
            feed,
            plunge_feed,
            ramp_feed,
            ramp_angle: _,
            stepdown,
            stepover,
            stock_to_leave,
        } = self;
        *name == other.name
            && *comment == other.comment
            && *rpm == other.rpm
            && *feed == other.feed
            && *plunge_feed == other.plunge_feed
            && *ramp_feed == other.ramp_feed
            && *stepdown == other.stepdown
            && *stepover == other.stepover
            && *stock_to_leave == other.stock_to_leave
    }

    /// The material it says it is for, as a stock's: none where it does not
    /// say.
    pub fn for_material(&self) -> Option<Material> {
        self.material.map(|kind| Material {
            grade: self.grade,
            ..Material::of(kind)
        })
    }

    /// Whether it is for `material`: of its kind, and for a steel of its
    /// grade as taken, a steel that does not say being mild on either side.
    pub fn is_for(&self, material: &Material) -> bool {
        self.for_material().is_some_and(|mine| {
            mine.kind == material.kind && mine.grade_taken() == material.grade_taken()
        })
    }

    /// Whether `other` is it in every value it gives an operation: what makes
    /// a worked-out preset the person's once one of them is changed.
    pub fn same_values(&self, other: &Self) -> bool {
        let values = |p: &Self| Self {
            name: String::new(),
            comment: String::new(),
            worked_out: false,
            ..p.clone()
        };
        values(self) == values(other)
    }
}

/// `base`, or `base 2`, `base 3`… if one of `presets` already has that name.
pub fn free_preset_name(presets: &[Preset], base: &str) -> String {
    let taken = |n: &str| presets.iter().any(|p| p.name == n);
    if !taken(base) {
        return base.to_string();
    }
    (2..)
        .map(|k| format!("{base} {k}"))
        .find(|n| !taken(n))
        .unwrap_or_default()
}

impl Default for ToolSpec {
    /// A 6 mm flat end mill: the commonest router cutter, and a sensible start.
    fn default() -> Self {
        Self {
            id: None,
            library_name: None,
            kind: ToolKind::Flat,
            diameter: 6.0,
            corner: 0.0,
            angle: None,
            tip_diameter: 0.0,
            pitch: None,
            rpm: default_rpm(),
            comment: String::new(),
            flutes: None,
            flute_length: None,
            shoulder_length: None,
            shank_diameter: None,
            overall_length: None,
            stickout: None,
            material: None,
            coating: None,
            centre_cutting: None,
            vendor: None,
            product: None,
            holder: None,
            spindle: SpindleDirection::default(),
            coolant: Coolant::default(),
            presets: Vec::new(),
        }
    }
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// Which way a spindle turns, seen from above.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpindleDirection {
    /// Clockwise: every ordinary right-hand cutter.
    #[default]
    Clockwise,
    /// Counter-clockwise, for a left-hand cutter.
    CounterClockwise,
}

impl SpindleDirection {
    /// Whether a pass cutting conventional, or else climbing, has the material
    /// on its right: climbing with a clockwise spindle, conventional with the
    /// other. Going round a wall round a hollow, which is outside the tool,
    /// that is going anticlockwise seen from above, as a 3D spiral's
    /// direction is turned into its way round.
    pub fn keeps_on_right(self, conventional: bool) -> bool {
        (self == Self::Clockwise) != conventional
    }
}

/// Coolant while a tool cuts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Coolant {
    /// None: dry, as a router usually cuts.
    #[default]
    Off,
    /// Flood.
    Flood,
    /// Mist.
    Mist,
}

/// What a cutter is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolMaterial {
    /// Solid carbide.
    Carbide,
    /// High-speed steel.
    Hss,
}

impl ToolMaterial {
    /// Its name, as a person says it.
    pub fn name(self) -> &'static str {
        match self {
            ToolMaterial::Carbide => "carbide",
            ToolMaterial::Hss => "HSS",
        }
    }

    /// What a tool that says it is made of `given` is taken to be made of:
    /// that, or carbide where it does not say, as most bits and end mills
    /// are.
    pub fn taken(given: Option<Self>) -> Self {
        given.unwrap_or(ToolMaterial::Carbide)
    }
}

/// What a cutter's edges are coated with: uncoated, or one of the common
/// coatings, by the chemistry its makers name it by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Coating {
    /// Bare: as the machine builder's and tool maker's sheets for aluminium
    /// and copper alloys are for.
    Uncoated,
    /// Titanium nitride, gold in colour.
    Tin,
    /// Titanium carbonitride.
    Ticn,
    /// Titanium aluminium nitride, TiAlN or AlTiN.
    Altin,
    /// Aluminium chromium nitride.
    Alcrn,
    /// Zirconium nitride.
    Zrn,
    /// Diamond-like carbon.
    Dlc,
}

impl Coating {
    /// Every coating, in the order a list offers them.
    pub const ALL: [Coating; 7] = [
        Coating::Uncoated,
        Coating::Tin,
        Coating::Ticn,
        Coating::Altin,
        Coating::Alcrn,
        Coating::Zrn,
        Coating::Dlc,
    ];

    /// Its name, as a person says it.
    pub fn name(self) -> &'static str {
        match self {
            Coating::Uncoated => "uncoated",
            Coating::Tin => "TiN",
            Coating::Ticn => "TiCN",
            Coating::Altin => "TiAlN or AlTiN",
            Coating::Alcrn => "AlCrN",
            Coating::Zrn => "ZrN",
            Coating::Dlc => "DLC",
        }
    }
}

/// A tool holder, or a spindle's nose, as a stack of segments from the face
/// the tool comes out of upward.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Holder {
    /// Its name, e.g. "ER20 collet chuck".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Segments, from the face that meets the tool upward.
    #[serde(default)]
    pub segments: Vec<HolderSegment>,
}

/// One segment of a holder: a cylinder, or where its diameters differ, a
/// taper, as an ER nut's chamfer or an ISO flange's groove is. A job file
/// writes a cylinder's as `diameter`, a taper's as `lower_diameter` and
/// `upper_diameter`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(try_from = "SegmentFile", into = "SegmentFile")]
pub struct HolderSegment {
    /// Length, in millimetres.
    pub length: f64,
    /// Diameter at its lower end, nearer the tool, in millimetres.
    pub lower_diameter: f64,
    /// Diameter at its upper end, in millimetres.
    pub upper_diameter: f64,
}

impl HolderSegment {
    /// A cylinder `diameter` across and `length` long.
    pub fn cylinder(diameter: f64, length: f64) -> Self {
        Self {
            length,
            lower_diameter: diameter,
            upper_diameter: diameter,
        }
    }

    /// Whether it is a cylinder.
    pub fn is_cylinder(&self) -> bool {
        self.lower_diameter.to_bits() == self.upper_diameter.to_bits()
    }
}

/// A holder segment as a job file writes it.
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SegmentFile {
    length: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    diameter: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lower_diameter: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    upper_diameter: Option<f64>,
}

impl TryFrom<SegmentFile> for HolderSegment {
    type Error = String;

    fn try_from(f: SegmentFile) -> Result<Self, String> {
        match (f.diameter, f.lower_diameter, f.upper_diameter) {
            (Some(d), None, None) => Ok(Self::cylinder(d, f.length)),
            (None, Some(lower), Some(upper)) => Ok(Self {
                length: f.length,
                lower_diameter: lower,
                upper_diameter: upper,
            }),
            _ => Err(
                "a holder segment has a `diameter`, or a `lower_diameter` and an `upper_diameter`"
                    .into(),
            ),
        }
    }
}

impl From<HolderSegment> for SegmentFile {
    fn from(s: HolderSegment) -> Self {
        let (diameter, lower, upper) = if s.is_cylinder() {
            (Some(s.lower_diameter), None, None)
        } else {
            (None, Some(s.lower_diameter), Some(s.upper_diameter))
        };
        Self {
            length: s.length,
            diameter,
            lower_diameter: lower,
            upper_diameter: upper,
        }
    }
}

/// A tool field that is not physically meaningful, and why.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{field}: {why}")]
pub struct ToolFieldError {
    /// Which field, as it is named in the file: `presets.feed` for a preset's.
    pub field: &'static str,
    /// Which preset, by position, for a preset's field.
    pub preset: Option<usize>,
    /// What is wrong with it.
    pub why: String,
}

fn default_rpm() -> u32 {
    18000
}

/// Cutter shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolKind {
    /// Square end.
    Flat,
    /// Ball nose.
    Ball,
    /// Corner radius.
    Bullnose,
    /// A cone: a V-bit, or a chamfer mill with a flat tip.
    Cone,
    /// A twist drill: its point is a cone, 118° unless its angle says otherwise.
    Drill,
    /// A single-profile thread mill: one tooth, a V of its profile angle
    /// ground for its pitch, on a narrower neck. It mills threads and nothing
    /// else.
    ThreadMill,
}

impl ToolKind {
    /// Every kind by its type name: the value of the `tool_type` formula
    /// variable and of a tool library CSV's `tool_type` column.
    pub const TYPE_NAMES: [(Self, &'static str); 6] = [
        (Self::Flat, "flat end mill"),
        (Self::Ball, "ball end mill"),
        (Self::Bullnose, "bull nose end mill"),
        (Self::Cone, "chamfer mill"),
        (Self::Drill, "drill"),
        (Self::ThreadMill, "thread mill"),
    ];

    /// This kind's type name, as `tool_type` gives it.
    pub fn type_name(self) -> &'static str {
        Self::TYPE_NAMES
            .iter()
            .find(|(k, _)| *k == self)
            .map_or("", |(_, name)| name)
    }

    /// The kind a type name, `name`, means, ignoring case: a spot drill is a
    /// drill, its point its angle, as the System library's are, so that a
    /// drilling can spot with it.
    pub fn from_type_name(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        if name == "spot drill" {
            return Some(Self::Drill);
        }
        Self::TYPE_NAMES
            .iter()
            .find(|(_, n)| *n == name)
            .map(|(k, _)| *k)
    }
}

/// The point angle a drill has when none is given.
pub const DRILL_POINT: f64 = 118.0;

/// The profile a thread mill's tooth has when none is given: ISO metric's and
/// unified's, 60°.
pub const THREAD_PROFILE: f64 = 60.0;

impl ToolSpec {
    /// Whether it and `other` are one tool as what is cut and posted with
    /// them reads them ([`ToolSpec::as_cut`]): the same in everything but
    /// which library tool each is and what it is called there, its coating and
    /// what each preset is for.
    /// Asked without copying either, as the app asks it of every operation's
    /// tool on every frame.
    // Figures are held to be exactly the same, as the tools' own equality
    // holds them: a tool as it was typed, not a measurement.
    #[allow(clippy::float_cmp)]
    pub fn cuts_as(&self, other: &Self) -> bool {
        // Every field is named, so a new one is put here on one side or the
        // other, and in `as_cut` with it: a test holds the two to agree.
        let Self {
            id: _,
            library_name: _,
            kind,
            diameter,
            corner,
            angle,
            tip_diameter,
            pitch,
            rpm,
            comment,
            flutes,
            flute_length,
            shoulder_length,
            shank_diameter,
            overall_length,
            stickout,
            material,
            coating: _,
            centre_cutting,
            vendor,
            product,
            holder,
            spindle,
            coolant,
            presets,
        } = self;
        *kind == other.kind
            && *diameter == other.diameter
            && *corner == other.corner
            && *angle == other.angle
            && *tip_diameter == other.tip_diameter
            && *pitch == other.pitch
            && *rpm == other.rpm
            && *comment == other.comment
            && *flutes == other.flutes
            && *flute_length == other.flute_length
            && *shoulder_length == other.shoulder_length
            && *shank_diameter == other.shank_diameter
            && *overall_length == other.overall_length
            && *stickout == other.stickout
            && *material == other.material
            && *centre_cutting == other.centre_cutting
            && *vendor == other.vendor
            && *product == other.product
            && *holder == other.holder
            && *spindle == other.spindle
            && *coolant == other.coolant
            && presets.len() == other.presets.len()
            && presets
                .iter()
                .zip(&other.presets)
                .all(|(a, b)| a.cuts_as(b))
    }

    /// It as what is cut and posted with it reads it: saying nothing of which
    /// library tool it is, of its coating, or of what each preset is for (its
    /// material, grade and ramp angle, and whether camcraft worked it out),
    /// none of which decides a move. So a job is not made out of date by a
    /// library that comes to say them, as the System library did of its
    /// presets' materials ([decision 0083]). A preset's speeds, feeds and
    /// depths decide no move either, a new operation only starting from
    /// them, but they stay: leaving them out would make every program posted
    /// before read as out of date.
    ///
    /// [decision 0083]: ../../../../docs/decisions/0083-metals.md
    pub fn as_cut(&self) -> Self {
        let mut it = self.clone();
        it.id = None;
        it.library_name = None;
        it.coating = None;
        for preset in &mut it.presets {
            preset.material = None;
            preset.grade = None;
            preset.worked_out = false;
            preset.ramp_angle = None;
        }
        it
    }

    /// It as the paths an operation's strategy makes with it read it
    /// ([`WorkStage::Paths`](super::WorkStage::Paths)): as it cuts, saying
    /// nothing of its speed, its flutes or its presets, which only feeds are
    /// worked out from (decision 0130).
    pub fn as_shaping(&self) -> Self {
        Self {
            rpm: 0,
            flutes: None,
            presets: Vec::new(),
            ..self.as_cut()
        }
    }

    /// What the library calls it, for a tool the job calls `name`.
    pub fn name_in_library<'a>(&'a self, name: &'a str) -> &'a str {
        self.library_name.as_deref().unwrap_or(name)
    }

    /// The radius of its corner, an expression's `tool_cornerRadius`: a ball's is
    /// half its diameter, a bullnose's its corner, any other's none.
    pub fn corner_radius(&self) -> f64 {
        match self.kind {
            ToolKind::Ball => self.diameter / 2.0,
            ToolKind::Bullnose => self.corner,
            ToolKind::Flat | ToolKind::Cone | ToolKind::Drill | ToolKind::ThreadMill => 0.0,
        }
    }

    /// A thread mill's tooth's profile angle, in degrees: its own, or
    /// [`THREAD_PROFILE`].
    pub fn thread_profile(&self) -> f64 {
        self.angle.unwrap_or(THREAD_PROFILE)
    }

    /// The radius of a thread mill's tooth at its root, where its flanks meet
    /// the neck: a V of its profile angle one pitch tall, its point at the
    /// cutting diameter. Never below zero: a tooth whose V would close before
    /// the axis comes to a point there.
    pub fn thread_root_radius(&self) -> f64 {
        let half = self.thread_profile().to_radians() / 2.0;
        let pitch = self.pitch.unwrap_or(0.0);
        (self.diameter / 2.0 - 0.5 * pitch / half.tan()).max(0.0)
    }

    /// How long its flutes are taken to be where it does not say: two
    /// diameters, as a common end mill's.
    pub fn assumed_flute_length(&self) -> f64 {
        2.0 * self.diameter
    }

    /// A drill's point angle, in degrees: its own, or [`DRILL_POINT`]. `None`
    /// for any other kind, which drills with no point.
    pub fn point_angle(&self) -> Option<f64> {
        (self.kind == ToolKind::Drill).then(|| self.angle.unwrap_or(DRILL_POINT))
    }

    /// Its flute length, an expression's `tool_fluteLength`: its own, or where it
    /// gives none, [`ToolSpec::assumed_flute_length`].
    pub fn flute_length(&self) -> f64 {
        self.flute_length
            .filter(|l| l.is_finite() && *l > 0.0)
            .unwrap_or_else(|| self.assumed_flute_length())
    }

    /// How far it is taken to stick out of its holder where it does not say:
    /// its flutes, and no less than three diameters, as a common end mill is
    /// held.
    pub fn assumed_stickout(&self) -> f64 {
        self.flute_length().max(3.0 * self.diameter)
    }

    /// How far it sticks out of its holder, tip to the holder's face: its own,
    /// or where it gives none, [`ToolSpec::assumed_stickout`].
    pub fn stickout(&self) -> f64 {
        self.stickout
            .filter(|l| l.is_finite() && *l > 0.0)
            .unwrap_or_else(|| self.assumed_stickout())
    }

    /// Its shank's diameter: its own, or where it gives none, its cutting
    /// diameter, as a common end mill's.
    pub fn shank_diameter(&self) -> f64 {
        self.shank_diameter
            .filter(|d| d.is_finite() && *d > 0.0)
            .unwrap_or(self.diameter)
    }

    /// The preset called `name`.
    pub fn preset(&self, name: &str) -> Option<&Preset> {
        self.presets.iter().find(|p| p.name == name)
    }

    /// Every problem with the tool's fields, each against the field it concerns,
    /// so an editor can show them where they are.
    pub fn check(&self) -> Vec<ToolFieldError> {
        let mut out = Vec::new();
        let mut bad = |field, why: String| {
            out.push(ToolFieldError {
                field,
                preset: None,
                why,
            });
        };
        let threading = self.kind == ToolKind::ThreadMill;
        let profile = self.thread_profile();
        let pointed = matches!(self.kind, ToolKind::Cone | ToolKind::Drill);
        if self.kind == ToolKind::Cone && self.angle.is_none() {
            bad("angle", "a V-bit or chamfer mill needs its angle".into());
        } else if !limits::DIAMETER.holds(self.diameter) {
            bad(
                "diameter",
                ToolError::BadRadius(self.diameter / 2.0).to_string(),
            );
        } else if let Some(a) = self.angle.filter(|a| pointed && !limits::ANGLE.holds(*a)) {
            bad("angle", ToolError::BadAngle(a).to_string());
        } else if threading && !self.pitch.is_some_and(|p| limits::PITCH.holds(p)) {
            bad(
                "pitch",
                "a thread mill needs the pitch its tooth is ground for, greater than zero".into(),
            );
        } else if threading && !limits::ANGLE.holds(profile) {
            bad(
                "angle",
                format!(
                    "a thread mill's profile angle is between 0 and 180 degrees, got {profile}"
                ),
            );
        } else if let Err(e) = self.build() {
            // What one setting is held against another: a corner, a tip.
            let field = match e {
                ToolError::BadRadius(_) => "diameter",
                ToolError::BadAngle(_) => "angle",
                ToolError::BadTip { .. } => "tip_diameter",
                ToolError::BadCorner { .. } | ToolError::ConeStock => "corner",
            };
            bad(field, e.to_string());
        }
        if !limits::RPM.holds(f64::from(self.rpm)) {
            bad("rpm", "spindle speed must be greater than zero".into());
        }
        if self
            .flutes
            .is_some_and(|f| !limits::FLUTES.holds(f64::from(f)))
        {
            bad("flutes", "a cutter has at least one flute".into());
        }
        let lengths = [
            ("flute_length", self.flute_length),
            ("shoulder_length", self.shoulder_length),
            ("shank_diameter", self.shank_diameter),
            ("overall_length", self.overall_length),
            ("stickout", self.stickout),
        ];
        for (field, value) in lengths {
            if let Some(v) = value
                && !limits::LENGTH.holds(v)
            {
                bad(field, format!("must be greater than zero, got {v}"));
            }
        }
        // Tip upward: the flutes end before the shoulder, the shoulder before the
        // holder, and what sticks out of the holder is part of the whole tool.
        let order = [
            ("flute_length", self.flute_length),
            ("shoulder_length", self.shoulder_length),
            ("stickout", self.stickout),
            ("overall_length", self.overall_length),
        ];
        let known: Vec<(&'static str, f64)> = order
            .iter()
            .filter_map(|(f, v)| v.map(|v| (*f, v)))
            .collect();
        let words = |field: &str| match field {
            "flute_length" => "the flute length",
            "shoulder_length" => "the shoulder length",
            "stickout" => "the stickout",
            _ => "the overall length",
        };
        for pair in known.windows(2) {
            if let [(shorter, a), (longer, b)] = pair
                && a > b
            {
                bad(
                    shorter,
                    format!("{a} mm is longer than {} ({b} mm)", words(longer)),
                );
            }
        }
        if let Some(h) = &self.holder {
            for (i, seg) in h.segments.iter().enumerate() {
                if [seg.lower_diameter, seg.upper_diameter, seg.length]
                    .iter()
                    .any(|v| !limits::HOLDER.holds(*v))
                {
                    bad(
                        "holder",
                        format!("segment {} needs positive diameters and a length", i + 1),
                    );
                }
            }
        }
        out.extend(self.check_presets());
        out
    }

    fn check_presets(&self) -> Vec<ToolFieldError> {
        let mut out = Vec::new();
        for (i, p) in self.presets.iter().enumerate() {
            let mut bad = |field, why: String| {
                out.push(ToolFieldError {
                    field,
                    preset: Some(i),
                    why,
                });
            };
            let name = p.name.trim();
            if name.is_empty() {
                bad("presets.name", "a preset needs a name".into());
            } else if self.presets.iter().take(i).any(|q| q.name.trim() == name) {
                bad(
                    "presets.name",
                    format!("there is already a preset '{name}'"),
                );
            }
            if p.rpm.is_some_and(|r| !limits::RPM.holds(f64::from(r))) {
                bad(
                    "presets.rpm",
                    "spindle speed must be greater than zero".into(),
                );
            }
            for (field, v) in [
                ("presets.feed", p.feed),
                ("presets.plunge_feed", p.plunge_feed),
                ("presets.ramp_feed", p.ramp_feed),
                ("presets.stepdown", p.stepdown),
                ("presets.stepover", p.stepover),
            ] {
                if let Some(v) = v
                    && !limits::PRESET.holds(v)
                {
                    bad(field, format!("must be greater than zero, got {v}"));
                }
            }
            if let Some(a) = p.ramp_angle
                && !super::limits::RAMP_ANGLE.holds(a)
            {
                bad(
                    "presets.ramp_angle",
                    format!("a ramp's angle is between 0 and 90 degrees, got {a}"),
                );
            }
            if let Some(g) = p.grade
                && p.material != Some(g.kind())
            {
                bad(
                    "presets.grade",
                    format!(
                        "a grade is a {}'s: say the preset is for {} or leave the grade out",
                        g.kind().name(),
                        g.kind().name()
                    ),
                );
            }
            if let Some(v) = p.stock_to_leave.and_then(|s| {
                [s.radial, s.axial]
                    .into_iter()
                    .find(|v| !limits::STOCK_TO_LEAVE.holds(*v))
            }) {
                bad(
                    "presets.stock_to_leave",
                    format!("stock to leave must be a number, got {v}"),
                );
            } else if let Some(s) = p.stock_to_leave
                && limits::DIAMETER.holds(self.diameter)
                && s.radial <= -self.diameter / 2.0
            {
                // As an operation's check has it with this tool: no less
                // beside than takes its whole radius.
                bad(
                    "presets.stock_to_leave",
                    format!(
                        "{} mm beside is more than the tool's radius taken away",
                        s.radial
                    ),
                );
            }
        }
        out
    }

    /// The cutter this describes.
    pub fn build(&self) -> Result<Cutter, ToolError> {
        let r = self.diameter / 2.0;
        match self.kind {
            ToolKind::Flat => Flat::new(r).map(Cutter::from),
            ToolKind::Ball => Ball::new(r).map(Cutter::from),
            ToolKind::Bullnose => Bullnose::new(r, self.corner).map(Cutter::from),
            ToolKind::Cone => {
                let angle = self.angle.unwrap_or(0.0);
                Cone::new(r, self.tip_diameter / 2.0, (angle / 2.0).to_radians()).map(Cutter::from)
            }
            ToolKind::Drill => {
                let angle = self.angle.unwrap_or(DRILL_POINT);
                Cone::new(r, 0.0, (angle / 2.0).to_radians()).map(Cutter::from)
            }
            // What its tooth sweeps, seen from above: below the tooth's point
            // its lower flank, rising from the root at the tip to the point at
            // the cutting diameter; above the point, the tool as wide as its
            // widest, since a height field cannot hold the thread's undercut
            // and the neck above the tooth only ever passes where the tooth
            // has cut. A chamfer mill's shape: a flat tip of the root's radius
            // and a flank at half the profile angle from level.
            ToolKind::ThreadMill => {
                let flank = 90.0 - self.thread_profile() / 2.0;
                Cone::new(r, self.thread_root_radius(), flank.to_radians()).map(Cutter::from)
            }
        }
    }
}
