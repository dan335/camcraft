//! What each metal a stock may be wants of a tool cutting it: one table, for
//! each kind and grade, from published charts and tables, each figure's
//! source and the conditions it holds for in [decision 0083].
//!
//! The chip reading reads the window of chips a tooth should take: from the
//! least any source gives at the tool's diameter ([`ForTool::least`]), no
//! thinner than the thinnest chip an edge cuts ([`THINNEST`]), to the most any
//! gives ([`ForTool::most`]). The rest, the surface speed a tool wants, the
//! cutting force, the steepest ramp and the coolant, is kept for the stages
//! after it: power and torque, presets worked out from the material, and
//! entries made for metal.
//!
//! Where no source was found for a figure it is not given.
//!
//! [decision 0083]: ../../../../docs/decisions/0083-metals.md

use crate::job::{Grade, MaterialKind, ToolMaterial};

/// One row of a source's chip chart: the chip load a tooth it gives for a
/// tool of one diameter, all in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    /// The tool's diameter.
    pub diameter: f64,
    /// The chip load a tooth it gives.
    pub fz: f64,
    /// The radial width it gives the figure for, where that is under half
    /// the diameter: there the chip a tooth takes is thinner than its chip
    /// load ([`thinned`]). None where it gives no width, or half the
    /// diameter or more, where the chip is the chip load.
    pub width: Option<f64>,
}

/// A row giving the chip load `fz` for a tool `diameter` across.
const fn one(diameter: f64, fz: f64) -> Row {
    Row {
        diameter,
        fz,
        width: None,
    }
}

/// A row giving the chip load `fz` for a tool `diameter` across cutting a
/// tenth of its diameter wide.
const fn tenth(diameter: f64, fz: f64) -> Row {
    Row {
        diameter,
        fz,
        width: Some(diameter / 10.0),
    }
}

impl Row {
    /// The chip a tooth takes at its chip load, in millimetres: thinned where
    /// its width is under half the diameter.
    pub fn chip(&self) -> f64 {
        self.fz * self.width.map_or(1.0, |w| thinned(w, self.diameter))
    }
}

/// The share of its chip load a tooth takes at its thickest, cutting `width`
/// wide with a tool `diameter` across: `2 √(r (1 − r))`, `r = width / D`,
/// under half the diameter (chip thinning, as in decisions 0054 and 0070),
/// all of it from half the diameter on.
pub fn thinned(width: f64, diameter: f64) -> f64 {
    if diameter <= 0.0 {
        return 1.0;
    }
    let r = (width / diameter).clamp(0.0, 1.0);
    if r >= 0.5 {
        1.0
    } else {
        2.0 * (r * (1.0 - r)).sqrt()
    }
}

/// The coolant sources say a tool wants in a metal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wants {
    /// Dry, or an air blast to clear the chips: water on a hot carbide edge
    /// cutting on and off cracks it.
    DryOrAir,
    /// A fluid, mist or flood.
    MistOrFlood,
    /// Flood.
    Flood,
    /// Dry, mist or flood alike.
    Any,
}

/// What one kind of tool wants in one metal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ForTool {
    /// The surface speed it wants, least and most, in m/min: from the least
    /// any source gives to the most any gives. None where no source was
    /// found.
    pub speed: Option<(f64, f64)>,
    /// Each source's chip chart, its rows in order of diameter: none where
    /// no source was found.
    pub sources: &'static [&'static [Row]],
    /// The coolant it wants: none where no source was found.
    pub coolant: Option<Wants>,
}

impl ForTool {
    /// Each source's chips at `diameter`, in millimetres: straight between
    /// its rows, and along its first two or last two past its ends.
    fn chips_at(&self, diameter: f64) -> impl Iterator<Item = f64> + '_ {
        self.sources.iter().map(move |rows| {
            let line: Vec<(f64, f64)> = rows.iter().map(|r| (r.diameter, r.chip())).collect();
            super::window::along(&line, diameter)
        })
    }

    /// The thinnest chip any of its sources gives a tool `diameter` across,
    /// in millimetres: the cautious end. None where it has no source.
    pub fn least(&self, diameter: f64) -> Option<f64> {
        self.chips_at(diameter).min_by(f64::total_cmp)
    }

    /// The thickest chip any of its sources gives a tool `diameter` across,
    /// in millimetres. None where it has no source.
    pub fn most(&self, diameter: f64) -> Option<f64> {
        self.chips_at(diameter).max_by(f64::total_cmp)
    }
}

/// What a tool wants in one metal of one grade.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metal {
    /// The kind of metal.
    pub kind: MaterialKind,
    /// Its grade, where its kind has grades.
    pub grade: Option<Grade>,
    /// What a solid carbide tool wants in it.
    pub carbide: ForTool,
    /// What a high-speed steel tool wants in it.
    pub hss: ForTool,
    /// Its specific cutting force for a chip 1 mm thick, kc1, in N/mm².
    pub kc1: f64,
    /// How fast the specific cutting force rises as the chip thins, mc:
    /// `kc = kc1 · h^(−mc)`.
    pub mc: f64,
    /// The steepest ramp it is entered at, in degrees.
    pub ramp: f64,
}

impl Metal {
    /// The figures for `kind` of `grade`, a steel that does not say being
    /// taken as mild: none where `kind` is no metal, or `grade` is not of it.
    pub fn of(kind: MaterialKind, grade: Option<Grade>) -> Option<&'static Metal> {
        let grade = grade.or_else(|| kind.unsaid_grade());
        METALS.iter().find(|m| m.kind == kind && m.grade == grade)
    }

    /// What a tool made of `tool` wants in it.
    pub fn for_tool(&self, tool: ToolMaterial) -> &ForTool {
        match tool {
            ToolMaterial::Carbide => &self.carbide,
            ToolMaterial::Hss => &self.hss,
        }
    }
}

/// The thinnest chip an edge is taken to cut in any metal, in millimetres,
/// rather than rub. Micro-milling studies find an edge starts to cut at 20%
/// to 35% of its rounding in steel, about 30% in aluminium and 17% in
/// copper, and a prepared, coated end mill's edge rounded about 20 µm: 4 to
/// 7 µm in steel. Weak evidence, none of it a tool maker's; the top of it is
/// taken.
pub const THINNEST: f64 = 0.007;

// The sources, as decision 0083 lists them.

/// A tool maker's general chart for solid carbide end mills, its row for
/// low-carbon and free-machining steels (it names 1018, 1045 and 12L14): no
/// width, depth or coating given.
const MAKER_LOW_CARBON: &[Row] = &[
    one(3.175, 0.013),
    one(6.35, 0.038),
    one(9.525, 0.051),
    one(12.7, 0.076),
];

/// The same chart's row for tool steels and the tougher alloy steels (it
/// names A2, O1, 4340 and H13).
const MAKER_TOUGH: &[Row] = &[
    one(3.175, 0.013),
    one(6.35, 0.025),
    one(9.525, 0.025),
    one(12.7, 0.025),
];

/// The same chart's row for wrought aluminium.
const MAKER_ALUMINIUM: &[Row] = &[
    one(3.175, 0.025),
    one(6.35, 0.051),
    one(9.525, 0.076),
    one(12.7, 0.102),
];

/// The same chart's row for yellow, leaded and red brass.
const MAKER_BRASS: &[Row] = &[
    one(3.175, 0.025),
    one(6.35, 0.051),
    one(9.525, 0.064),
    one(12.7, 0.076),
];

/// A machine builder's sheet for solid carbide end mills, its rows for
/// non-alloy and low-alloy steel, to about 275 HB and at 300 to 350 HB alike:
/// side cutting half the diameter wide and one and a half deep, or slotting
/// one deep, at the same chip.
const BUILDER_STEEL: &[Row] = &[
    one(3.0, 0.005),
    one(6.0, 0.015),
    one(10.0, 0.038),
    one(12.0, 0.048),
];

/// The same sheet's row for high-alloy and tool steel.
const BUILDER_TOOL: &[Row] = &[
    one(3.0, 0.0025),
    one(6.0, 0.010),
    one(10.0, 0.028),
    one(12.0, 0.033),
];

/// The same builder's sheet for two-flute uncoated carbide in aluminium,
/// slotting a diameter wide and half deep.
const BUILDER_ALUMINIUM_2F: &[Row] = &[
    one(3.0, 0.036),
    one(6.0, 0.061),
    one(10.0, 0.107),
    one(12.0, 0.132),
];

/// The same builder's sheets for three-flute uncoated carbide in aluminium,
/// slotting a diameter wide and deep, or side cutting half wide and one and
/// a half deep, at the same chip.
const BUILDER_ALUMINIUM_3F: &[Row] = &[
    one(3.0, 0.025),
    one(6.0, 0.076),
    one(10.0, 0.114),
    one(12.0, 0.152),
];

/// The same three-flute sheets in copper alloys.
const BUILDER_COPPER_3F: &[Row] = &[
    one(3.0, 0.020),
    one(6.0, 0.051),
    one(10.0, 0.102),
    one(12.0, 0.127),
];

/// Another tool maker's catalogue, two-flute uncoated carbide, in
/// aluminium.
const CATALOGUE_ALUMINIUM: &[Row] = &[
    one(3.175, 0.038),
    one(6.35, 0.076),
    one(9.525, 0.127),
    one(12.7, 0.152),
];

/// The same catalogue in brass and bronze.
const CATALOGUE_BRASS: &[Row] = &[
    one(3.175, 0.025),
    one(6.35, 0.051),
    one(9.525, 0.066),
    one(12.7, 0.071),
];

/// A university's machine-shop guide, carbide end mills in mild steel.
const GUIDE_CARBIDE_STEEL: &[Row] = &[one(3.175, 0.025), one(6.35, 0.051), one(12.7, 0.076)];

/// The same guide, HSS end mills in mild steel.
const GUIDE_HSS_STEEL: &[Row] = &[one(3.175, 0.013), one(6.35, 0.025), one(12.7, 0.051)];

/// The same guide, carbide end mills in aluminium.
const GUIDE_CARBIDE_ALUMINIUM: &[Row] = &[one(3.175, 0.025), one(6.35, 0.051), one(12.7, 0.102)];

/// The same guide, HSS end mills in aluminium.
const GUIDE_HSS_ALUMINIUM: &[Row] = &[one(3.175, 0.025), one(6.35, 0.038), one(12.7, 0.051)];

/// The same guide in brass: one row, for carbide and HSS alike.
const GUIDE_BRASS: &[Row] = &[one(3.175, 0.025), one(6.35, 0.051), one(12.7, 0.076)];

/// The machine builder's sheet for uncoated 8% cobalt HSS end mills, four
/// flutes, side cutting a tenth of the diameter wide: its row for steel of
/// about 0.15% carbon, annealed.
const COBALT_LOW_CARBON: &[Row] = &[tenth(6.0, 0.025), tenth(10.0, 0.046), tenth(12.0, 0.064)];

/// The same sheet's row for steel of about 0.45% carbon, low-alloy and tool
/// steel, annealed.
const COBALT_ANNEALED: &[Row] = &[tenth(6.0, 0.023), tenth(10.0, 0.043), tenth(12.0, 0.056)];

/// The same sheet's row for steel of 300 to 350 HB.
const COBALT_HARD: &[Row] = &[tenth(6.0, 0.015), tenth(10.0, 0.043), tenth(12.0, 0.048)];

/// The same sheet's row for aluminium.
const COBALT_ALUMINIUM: &[Row] = &[tenth(6.35, 0.020), tenth(9.525, 0.048), tenth(12.7, 0.056)];

/// The steepest ramp a tool maker's guide to entries gives for ferrous
/// metals, of 1° to 3°, in degrees.
const FERROUS_RAMP: f64 = 3.0;

/// The steepest the same guide gives for non-ferrous metals, of 3° to 10°.
const NON_FERROUS_RAMP: f64 = 10.0;

/// What a carbide tool wants in steel, of every grade, but its chips: dry or
/// an air blast.
const STEEL_COOLANT: Option<Wants> = Some(Wants::DryOrAir);

/// The metals, each kind and grade once.
pub const METALS: [Metal; 6] = [
    Metal {
        kind: MaterialKind::Steel,
        grade: Some(Grade::Mild),
        carbide: ForTool {
            speed: Some((30.0, 168.0)),
            sources: &[MAKER_LOW_CARBON, BUILDER_STEEL, GUIDE_CARBIDE_STEEL],
            coolant: STEEL_COOLANT,
        },
        hss: ForTool {
            speed: Some((30.0, 37.0)),
            sources: &[COBALT_LOW_CARBON, GUIDE_HSS_STEEL],
            coolant: None,
        },
        kc1: 1600.0,
        mc: 0.23,
        ramp: FERROUS_RAMP,
    },
    Metal {
        kind: MaterialKind::Steel,
        grade: Some(Grade::AlloyAnnealed),
        carbide: ForTool {
            speed: Some((15.0, 168.0)),
            sources: &[MAKER_TOUGH, BUILDER_STEEL],
            coolant: STEEL_COOLANT,
        },
        hss: ForTool {
            speed: Some((27.0, 32.0)),
            sources: &[COBALT_ANNEALED],
            coolant: None,
        },
        kc1: 1775.0,
        mc: 0.24,
        ramp: FERROUS_RAMP,
    },
    Metal {
        kind: MaterialKind::Steel,
        grade: Some(Grade::AlloyPreHardened),
        carbide: ForTool {
            speed: Some((15.0, 117.0)),
            sources: &[MAKER_TOUGH, BUILDER_STEEL],
            coolant: STEEL_COOLANT,
        },
        hss: ForTool {
            speed: Some((14.0, 15.0)),
            sources: &[COBALT_HARD],
            coolant: None,
        },
        kc1: 1800.0,
        mc: 0.24,
        ramp: FERROUS_RAMP,
    },
    Metal {
        kind: MaterialKind::Steel,
        grade: Some(Grade::ToolAnnealed),
        carbide: ForTool {
            speed: Some((15.0, 76.0)),
            sources: &[MAKER_TOUGH, BUILDER_TOOL],
            coolant: STEEL_COOLANT,
        },
        hss: ForTool {
            speed: Some((27.0, 32.0)),
            sources: &[COBALT_ANNEALED],
            coolant: None,
        },
        kc1: 2450.0,
        mc: 0.23,
        ramp: FERROUS_RAMP,
    },
    Metal {
        kind: MaterialKind::Aluminium,
        grade: None,
        carbide: ForTool {
            speed: Some((101.0, 701.0)),
            sources: &[
                BUILDER_ALUMINIUM_2F,
                BUILDER_ALUMINIUM_3F,
                MAKER_ALUMINIUM,
                CATALOGUE_ALUMINIUM,
                GUIDE_CARBIDE_ALUMINIUM,
            ],
            coolant: Some(Wants::MistOrFlood),
        },
        hss: ForTool {
            speed: Some((76.0, 111.0)),
            sources: &[COBALT_ALUMINIUM, GUIDE_HSS_ALUMINIUM],
            coolant: Some(Wants::Flood),
        },
        kc1: 800.0,
        mc: 0.25,
        ramp: NON_FERROUS_RAMP,
    },
    Metal {
        kind: MaterialKind::Brass,
        grade: None,
        carbide: ForTool {
            speed: Some((91.0, 457.0)),
            sources: &[BUILDER_COPPER_3F, MAKER_BRASS, CATALOGUE_BRASS, GUIDE_BRASS],
            coolant: Some(Wants::Any),
        },
        hss: ForTool {
            speed: Some((45.0, 80.0)),
            sources: &[GUIDE_BRASS],
            coolant: Some(Wants::Any),
        },
        kc1: 740.0,
        mc: 0.26,
        ramp: NON_FERROUS_RAMP,
    },
];

/// How a metal of `kind` is cut deeper than its charts' depth: `(depth in
/// diameters, share of the most)`, straight between, and no less than half
/// past the last. The machine builder's sheets give their chip side cutting
/// one and a half diameters deep in steel and in copper alloys, and halve the
/// feed for a tool whose flutes are more than three diameters long, which a
/// cut that deep needs; in aluminium its two-flute sheet side cuts one
/// diameter deep, and that, the shallower, is taken.
pub fn deeper(kind: MaterialKind) -> &'static [(f64, f64)] {
    match kind {
        MaterialKind::Aluminium => &[(1.0, 1.0), (3.0, 0.5)],
        _ => &[(1.5, 1.0), (3.0, 0.5)],
    }
}

/// How deep a full-width cut in a metal of `kind` may go, in diameters: the
/// machine builder's sheets slot steel and copper alloys one diameter deep at
/// the chip they give, and aluminium one diameter with three flutes and half
/// of one with two; the shallower is taken.
pub fn slot_depth(kind: MaterialKind) -> f64 {
    match kind {
        MaterialKind::Aluminium => 0.5,
        _ => 1.0,
    }
}
