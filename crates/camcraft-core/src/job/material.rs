//! What a stock is made of: the kind of material, the wood where it is one,
//! which way its grain runs ([decision 0061]), and a steel's grade
//! ([decision 0083]).
//!
//! The kind alone is enough for the chip reading: it chooses the window of
//! chips a bit wants ([`crate::job::chip_window::Window`]). A species, or a density
//! typed in, gives its density; a grain direction lets a run flag walls cut
//! against the grain. A metal takes none of those, and a steel may say
//! its grade, which picks its figures ([`crate::job::metal`]). Nothing here
//! changes a path or a program.
//!
//! [decision 0061]: ../../../../docs/decisions/0061-what-the-stock-is-made-of.md
//! [decision 0083]: ../../../../docs/decisions/0083-metals.md

use glam::DVec2;
use serde::{Deserialize, Serialize};

/// What a stock is made of.
///
/// Left out of a stock, it is not said, and the chip reading takes it to be
/// hardwood, and says so.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    /// The kind of material.
    pub kind: MaterialKind,
    /// The wood, where it is one of a short list: its density follows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub species: Option<Species>,
    /// Its density in kg/m³, typed in, for a wood not on the list or a
    /// board: in place of a species.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<f64>,
    /// Which way its grain runs, in the stock's XY.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grain: Option<Grain>,
    /// A steel's grade, from a short list: a steel that does not say is
    /// taken to be mild, and what reads it says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grade: Option<Grade>,
}

impl Material {
    /// A material of `kind`, saying nothing else.
    pub fn of(kind: MaterialKind) -> Self {
        Self {
            kind,
            species: None,
            density: None,
            grain: None,
            grade: None,
        }
    }

    /// Its density in kg/m³ at 12% moisture: the species', or the one typed
    /// in; none where neither is given.
    pub fn density(&self) -> Option<f64> {
        self.density.or_else(|| self.species.map(Species::density))
    }

    /// Its grade as it is taken: the one it gives, or for a steel that gives
    /// none, mild; none for a kind that has no grades.
    pub fn grade_taken(&self) -> Option<Grade> {
        self.kind.grade_taken(self.grade)
    }

    /// Its name, as a person says it: the kind, or for a steel its grade's
    /// name, as it is taken (`"mild steel"` for a steel that does not say).
    pub fn name(&self) -> &'static str {
        named(self.kind, self.grade_taken())
    }
}

/// The name of `kind` of `grade`, as a person says it: a steel by its grade,
/// any other by its kind.
pub fn named(kind: MaterialKind, grade: Option<Grade>) -> &'static str {
    match grade {
        Some(g) if g.kind() == kind => g.material_name(),
        _ => kind.name(),
    }
}

/// The families of material a list offers its kinds in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// Solid wood.
    Wood,
    /// Boards made of wood.
    Board,
    /// Plastics.
    Plastic,
    /// Metals.
    Metal,
}

impl Family {
    /// Every family, in the order a list offers them.
    pub const ALL: [Family; 4] = [Family::Wood, Family::Board, Family::Plastic, Family::Metal];

    /// Its name, as a list's heading says it.
    pub fn name(self) -> &'static str {
        match self {
            Family::Wood => "Wood",
            Family::Board => "Boards",
            Family::Plastic => "Plastics",
            Family::Metal => "Metals",
        }
    }

    /// Its kinds, in the order a list offers them.
    pub fn kinds(self) -> impl Iterator<Item = MaterialKind> {
        MaterialKind::ALL
            .into_iter()
            .filter(move |k| k.family() == self)
    }
}

/// The kinds of material a stock may be: each chooses a chart of the chips a
/// tool wants, where one is published ([`crate::job::chip_window::Window::for_bit`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MaterialKind {
    /// Pine, fir, cedar and the like.
    Softwood,
    /// Maple, oak, walnut and the like: what a stock that does not say is
    /// taken to be.
    Hardwood,
    /// Plywood, soft or hard.
    Plywood,
    /// MDF, and particleboard with it.
    Mdf,
    /// Hard plastics: acrylic, polycarbonate and the like.
    HardPlastic,
    /// Soft plastics: HDPE, UHMW and the like. No chart for them was found
    /// on the same footing as the rest, so their chips are not measured.
    SoftPlastic,
    /// Steel, of a grade from a short list ([`Grade`]); mild where it does
    /// not say.
    Steel,
    /// Wrought aluminium: plate and bar, not castings.
    Aluminium,
    /// Brass, free-cutting. Its chips are held to the window the metal table
    /// gives ([`crate::job::metal`]).
    Brass,
}

impl MaterialKind {
    /// Every kind, in the order a list offers them.
    pub const ALL: [MaterialKind; 9] = [
        MaterialKind::Softwood,
        MaterialKind::Hardwood,
        MaterialKind::Plywood,
        MaterialKind::Mdf,
        MaterialKind::HardPlastic,
        MaterialKind::SoftPlastic,
        MaterialKind::Steel,
        MaterialKind::Aluminium,
        MaterialKind::Brass,
    ];

    /// Its name, as a person says it.
    pub fn name(self) -> &'static str {
        match self {
            MaterialKind::Softwood => "softwood",
            MaterialKind::Hardwood => "hardwood",
            MaterialKind::Plywood => "plywood",
            MaterialKind::Mdf => "MDF",
            MaterialKind::HardPlastic => "hard plastic",
            MaterialKind::SoftPlastic => "soft plastic",
            MaterialKind::Steel => "steel",
            MaterialKind::Aluminium => "aluminium",
            MaterialKind::Brass => "brass",
        }
    }

    /// The family a list offers it in.
    pub fn family(self) -> Family {
        match self {
            MaterialKind::Softwood | MaterialKind::Hardwood => Family::Wood,
            MaterialKind::Plywood | MaterialKind::Mdf => Family::Board,
            MaterialKind::HardPlastic | MaterialKind::SoftPlastic => Family::Plastic,
            MaterialKind::Steel | MaterialKind::Aluminium | MaterialKind::Brass => Family::Metal,
        }
    }

    /// Whether it is solid wood, whose species may be given.
    pub fn is_wood(self) -> bool {
        self.family() == Family::Wood
    }

    /// Whether it has a grain, a way its fibres run that a cut can tear
    /// against: solid wood only. Plywood, whose plies cross, MDF, plastics
    /// and metals have none.
    pub fn has_grain(self) -> bool {
        self.is_wood()
    }

    /// Whether it is a metal: it takes no species, density or grain, and its
    /// chips are held to its own figures ([`crate::job::metal`]).
    pub fn is_metal(self) -> bool {
        self.family() == Family::Metal
    }

    /// The species of its kind, in the order a list offers them.
    pub fn species(self) -> impl Iterator<Item = Species> {
        Species::ALL.into_iter().filter(move |s| s.kind() == self)
    }

    /// The grades of its kind, in the order a list offers them: none for a
    /// kind that has no grades.
    pub fn grades(self) -> impl Iterator<Item = Grade> {
        Grade::ALL.into_iter().filter(move |g| g.kind() == self)
    }

    /// The grade a stock of this kind that says `given` is taken to be: the
    /// one given, or where it gives none, mild for a steel and none for a
    /// kind that has no grades.
    pub fn grade_taken(self, given: Option<Grade>) -> Option<Grade> {
        given.or_else(|| (self == MaterialKind::Steel).then_some(Grade::Mild))
    }
}

/// A steel's grade, as a person who bought it knows it: no hardness to
/// measure. Each picks its own figures ([`crate::job::metal`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Grade {
    /// Mild steel: low-carbon, under about 0.25% carbon, free-machining with
    /// it. What a steel that does not say is taken to be.
    Mild,
    /// Medium-carbon and low-alloy steel, annealed: as bought, soft.
    AlloyAnnealed,
    /// Low-alloy steel bought pre-hardened, about 28 to 32 HRC.
    AlloyPreHardened,
    /// Tool steel, annealed: as bought, before it is hardened.
    ToolAnnealed,
}

impl Grade {
    /// Every grade, in the order a list offers them.
    pub const ALL: [Grade; 4] = [
        Grade::Mild,
        Grade::AlloyAnnealed,
        Grade::AlloyPreHardened,
        Grade::ToolAnnealed,
    ];

    /// The kind it is a grade of.
    pub fn kind(self) -> MaterialKind {
        MaterialKind::Steel
    }

    /// Its name, as a list offers it.
    pub fn name(self) -> &'static str {
        match self {
            Grade::Mild => "mild",
            Grade::AlloyAnnealed => "alloy, annealed",
            Grade::AlloyPreHardened => "alloy, pre-hardened",
            Grade::ToolAnnealed => "tool steel, annealed",
        }
    }

    /// The material's name, as a person says it: "mild steel".
    pub fn material_name(self) -> &'static str {
        match self {
            Grade::Mild => "mild steel",
            Grade::AlloyAnnealed => "annealed alloy steel",
            Grade::AlloyPreHardened => "pre-hardened alloy steel",
            Grade::ToolAnnealed => "annealed tool steel",
        }
    }
}

/// A wood on the short list, each with its specific gravity at 12% moisture
/// as the US Forest Products Laboratory's *Wood Handbook* (FPL-GTR-190,
/// 2010, Table 5-3a, the "12%" rows) gives it: based on its weight oven-dry
/// and its volume at 12% moisture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Species {
    /// Ash, white.
    Ash,
    /// Basswood, American.
    Basswood,
    /// Beech, American.
    Beech,
    /// Birch, yellow.
    Birch,
    /// Cherry, black.
    Cherry,
    /// Hickory, shagbark.
    Hickory,
    /// Hard maple: sugar maple.
    HardMaple,
    /// Soft maple: red maple.
    SoftMaple,
    /// Northern red oak.
    RedOak,
    /// White oak.
    WhiteOak,
    /// Yellow-poplar.
    Poplar,
    /// Black walnut.
    Walnut,
    /// Western redcedar.
    Cedar,
    /// Douglas-fir, coast.
    DouglasFir,
    /// Eastern white pine.
    WhitePine,
    /// Ponderosa pine.
    PonderosaPine,
    /// Southern yellow pine: loblolly.
    YellowPine,
}

impl Species {
    /// Every species, hardwoods then softwoods, each by name.
    pub const ALL: [Species; 17] = [
        Species::Ash,
        Species::Basswood,
        Species::Beech,
        Species::Birch,
        Species::Cherry,
        Species::Hickory,
        Species::HardMaple,
        Species::SoftMaple,
        Species::RedOak,
        Species::WhiteOak,
        Species::Poplar,
        Species::Walnut,
        Species::Cedar,
        Species::DouglasFir,
        Species::WhitePine,
        Species::PonderosaPine,
        Species::YellowPine,
    ];

    /// Its name, as a person says it.
    pub fn name(self) -> &'static str {
        match self {
            Species::Ash => "ash",
            Species::Basswood => "basswood",
            Species::Beech => "beech",
            Species::Birch => "birch",
            Species::Cherry => "cherry",
            Species::Hickory => "hickory",
            Species::HardMaple => "hard maple",
            Species::SoftMaple => "soft maple",
            Species::RedOak => "red oak",
            Species::WhiteOak => "white oak",
            Species::Poplar => "poplar",
            Species::Walnut => "walnut",
            Species::Cedar => "cedar",
            Species::DouglasFir => "Douglas fir",
            Species::WhitePine => "white pine",
            Species::PonderosaPine => "ponderosa pine",
            Species::YellowPine => "yellow pine",
        }
    }

    /// Softwood or hardwood.
    pub fn kind(self) -> MaterialKind {
        match self {
            Species::Cedar
            | Species::DouglasFir
            | Species::WhitePine
            | Species::PonderosaPine
            | Species::YellowPine => MaterialKind::Softwood,
            _ => MaterialKind::Hardwood,
        }
    }

    /// Its specific gravity at 12% moisture, as the handbook gives it.
    pub fn specific_gravity(self) -> f64 {
        match self {
            Species::Ash => 0.60,
            Species::Basswood => 0.37,
            Species::Beech => 0.64,
            Species::Birch => 0.62,
            Species::Cherry => 0.50,
            Species::Hickory => 0.72,
            Species::HardMaple | Species::RedOak => 0.63,
            Species::SoftMaple => 0.54,
            Species::WhiteOak => 0.68,
            Species::Poplar => 0.42,
            Species::Walnut => 0.55,
            Species::Cedar => 0.32,
            Species::DouglasFir => 0.48,
            Species::WhitePine => 0.35,
            Species::PonderosaPine => 0.40,
            Species::YellowPine => 0.51,
        }
    }

    /// Its density at 12% moisture in kg/m³, by the handbook's own rule
    /// (chapter 4, Eq. 4-12): `1000 · G · (1 + 12/100)`, the water it holds
    /// counted. Hard maple comes to 706.
    pub fn density(self) -> f64 {
        WATER * self.specific_gravity() * (1.0 + DRY / 100.0)
    }
}

/// The density of water, kg/m³, that a specific gravity is of.
const WATER: f64 = 1000.0;

/// The moisture, in percent, a species' figures are for: a board dried for
/// use indoors.
const DRY: f64 = 12.0;

/// Which way a stock's grain runs, seen from above in its own XY, the way
/// the fibres lie along its face.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Grain {
    /// Along X or along Y.
    Along(GrainAxis),
    /// At an angle in degrees from X towards Y.
    Angle(f64),
}

/// An axis a grain may run along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GrainAxis {
    /// Along X.
    X,
    /// Along Y.
    Y,
}

impl Grain {
    /// Its angle from X towards Y, in degrees.
    pub fn degrees(self) -> f64 {
        match self {
            Grain::Along(GrainAxis::X) => 0.0,
            Grain::Along(GrainAxis::Y) => 90.0,
            Grain::Angle(a) => a,
        }
    }

    /// A unit vector along it, in the stock's XY: one of the two ways along
    /// the line, as a grain has no way it points.
    pub fn direction(self) -> DVec2 {
        DVec2::from_angle(self.degrees().to_radians())
    }
}
