//! What a stock is made of: the kind of material, the wood where it is one,
//! and which way its grain runs ([decision 0061]).
//!
//! The kind alone is enough for the chip reading: it chooses the window of
//! chips a bit wants ([`crate::load::Window`]). A species, or a density
//! typed in, gives the density the force and power of a cut follow
//! ([`crate::load::cutting_figure`]); a grain direction lets a run flag walls
//! cut against the grain. Nothing here changes a path or a program.
//!
//! [decision 0061]: ../../../../docs/decisions/0061-what-the-stock-is-made-of.md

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
}

impl Material {
    /// A material of `kind`, saying nothing else.
    pub fn of(kind: MaterialKind) -> Self {
        Self {
            kind,
            species: None,
            density: None,
            grain: None,
        }
    }

    /// Its density in kg/m³ at 12% moisture: the species', or the one typed
    /// in; none where neither is given.
    pub fn density(&self) -> Option<f64> {
        self.density.or_else(|| self.species.map(Species::density))
    }
}

/// The kinds of material a stock may be: each chooses a bit maker's chip
/// window, where one is published ([`crate::load::Window::for_bit`]).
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
}

impl MaterialKind {
    /// Every kind, in the order a list offers them.
    pub const ALL: [MaterialKind; 6] = [
        MaterialKind::Softwood,
        MaterialKind::Hardwood,
        MaterialKind::Plywood,
        MaterialKind::Mdf,
        MaterialKind::HardPlastic,
        MaterialKind::SoftPlastic,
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
        }
    }

    /// Whether it is solid wood, whose species may be given.
    pub fn is_wood(self) -> bool {
        matches!(self, MaterialKind::Softwood | MaterialKind::Hardwood)
    }

    /// The species of its kind, in the order a list offers them.
    pub fn species(self) -> impl Iterator<Item = Species> {
        Species::ALL.into_iter().filter(move |s| s.kind() == self)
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
