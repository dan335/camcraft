//! What each metal a stock may be wants of a tool cutting it: one table, for
//! each kind and grade, from published charts and tables, each figure's
//! source and the conditions it holds for in [decision 0083].
//!
//! The chip reading reads the window of chips a tooth should take: from the
//! least any source gives at the tool's diameter ([`ForTool::least`]), no
//! thinner than the thinnest chip an edge cuts ([`THINNEST`]), to the most any
//! gives ([`ForTool::most`]). The rest, the surface speed a tool wants, the
//! cutting force, the steepest ramp and the coolant, is read by the power
//! and torque each move asks ([`crate::load::power`]), the presets worked out from
//! the material, the entries made for metal and the check of the coolant.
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
            crate::job::chip_window::along(&line, diameter)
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

/// What one kind of drill wants in one metal ([decision 0083] stage 7):
/// its surface speed and each source's feed a revolution by diameter.
///
/// [decision 0083]: ../../../../docs/decisions/0083-metals.md
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ForDrill {
    /// The surface speed it wants, least and most, in m/min: from the least
    /// any source gives to the most any gives, for drills 3 mm across and
    /// up.
    pub speed: (f64, f64),
    /// Each source's feed a revolution, the low end of each figure it gives,
    /// as `(diameter, mm a revolution)` in order of diameter. A source that
    /// gives a feed for a band of diameters is read at the band's largest,
    /// which under-reads it inside the band.
    pub sources: &'static [&'static [(f64, f64)]],
}

impl ForDrill {
    /// The least feed a revolution any source gives a drill `diameter`
    /// across, in millimetres: each source straight between its rows and
    /// along its first two or last two past its ends, as decision 0054 reads
    /// a chart, never under nought.
    pub fn least(&self, diameter: f64) -> Option<f64> {
        self.sources
            .iter()
            .map(|rows| crate::job::chip_window::along(rows, diameter).max(0.0))
            .min_by(f64::total_cmp)
    }
}

/// What a drill wants in one metal: HSS and carbide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drills {
    /// A high-speed steel twist drill.
    pub hss: ForDrill,
    /// A solid carbide drill.
    pub carbide: ForDrill,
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
    /// What a drill wants in it.
    pub drills: Drills,
}

impl Metal {
    /// What a drill made of `tool` wants in it.
    pub fn drill(&self, tool: ToolMaterial) -> &ForDrill {
        match tool {
            ToolMaterial::Carbide => &self.drills.carbide,
            ToolMaterial::Hss => &self.drills.hss,
        }
    }

    /// The figures for `kind` of `grade`, a steel that does not say being
    /// taken as mild: none where `kind` is no metal, or `grade` is not of it.
    pub fn of(kind: MaterialKind, grade: Option<Grade>) -> Option<&'static Metal> {
        let grade = kind.grade_taken(grade);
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

// Drills, as decision 0083's stage 7 lists the sources: each the low end of
// the feed a revolution it gives, in millimetres, by diameter.

/// A machine builder's sheet for HSS-cobalt drills, its standard feeds:
/// steel of about 0.15% and 0.45% carbon, low-alloy steel to 275 HB and
/// tool steel, annealed.
const HSS_BUILDER: &[(f64, f64)] = &[(3.0, 0.06), (6.0, 0.12), (10.0, 0.16), (13.0, 0.18)];

/// The same sheet's reduced feeds: low-alloy steel at 300 HB.
const HSS_BUILDER_REDUCED: &[(f64, f64)] = &[(3.0, 0.02), (6.0, 0.04), (10.0, 0.08), (13.0, 0.12)];

/// The same sheet's feeds in wrought aluminium.
const HSS_BUILDER_ALUMINIUM: &[(f64, f64)] =
    &[(3.0, 0.07), (6.0, 0.12), (10.0, 0.16), (13.0, 0.22)];

/// A tool maker's page for uncoated HSS jobber drills, carbon steels.
const HSS_MAKER_CARBON: &[(f64, f64)] =
    &[(3.0, 0.071), (6.35, 0.119), (10.0, 0.173), (12.0, 0.188)];

/// The same page, alloy and hardened steels.
const HSS_MAKER_ALLOY: &[(f64, f64)] = &[(3.0, 0.058), (6.35, 0.112), (10.0, 0.145), (12.0, 0.163)];

/// The same page, mould steels (and stainless).
const HSS_MAKER_MOULD: &[(f64, f64)] = &[(3.0, 0.053), (6.35, 0.097), (10.0, 0.127), (12.0, 0.145)];

/// The same page, aluminium alloys and other non-ferrous metals.
const HSS_MAKER_NON_FERROUS: &[(f64, f64)] =
    &[(3.0, 0.061), (6.35, 0.112), (10.0, 0.145), (12.0, 0.168)];

/// A second tool maker's page for HSS jobber drills, low-carbon steel.
const HSS_SECOND_MILD: &[(f64, f64)] = &[(3.0, 0.102), (6.0, 0.127), (10.0, 0.203), (12.0, 0.229)];

/// The same page in aluminium, and in copper and its alloys, alike.
const HSS_SECOND_NON_FERROUS: &[(f64, f64)] =
    &[(3.0, 0.051), (6.0, 0.127), (10.0, 0.203), (12.0, 0.229)];

/// A third tool maker's pages for HSS drills, alloy steel of 23 to 34 HRC.
const HSS_THIRD_ALLOY: &[(f64, f64)] = &[(3.0, 0.079), (6.0, 0.119), (10.0, 0.180), (12.0, 0.201)];

/// The German Copper Institute's monograph i.18, HSS drills in free-cutting
/// brass, by bands of diameter (3 to 5, 5 to 8, 8 to 12, 12 to 16 mm).
const HSS_DKI: &[(f64, f64)] = &[(5.0, 0.10), (8.0, 0.16), (12.0, 0.25), (16.0, 0.32)];

/// The machine builder's sheet for solid carbide drills, its first feeds:
/// non-alloy steel to 250 HB and low-alloy steel to 275 HB.
const CARBIDE_BUILDER_A: &[(f64, f64)] = &[
    (3.0, 0.06),
    (4.0, 0.08),
    (5.0, 0.14),
    (6.0, 0.16),
    (8.0, 0.18),
    (10.0, 0.19),
    (12.0, 0.21),
    (16.0, 0.25),
    (20.0, 0.30),
];

/// The same sheet's second: low-alloy steel at 300 HB and tool steel at 200.
const CARBIDE_BUILDER_B: &[(f64, f64)] = &[
    (3.0, 0.04),
    (4.0, 0.07),
    (5.0, 0.10),
    (6.0, 0.12),
    (8.0, 0.14),
    (10.0, 0.15),
    (12.0, 0.17),
    (16.0, 0.19),
    (20.0, 0.22),
];

/// A tool maker's data for solid carbide drills, its steels' rows, which
/// give the same low ends from low-carbon to tool steel, annealed, and
/// low-alloy to 350 HB: by bands of diameter (3 to 5, 5.1 to 8, 8.1 to 12,
/// 12.1 to 16, 16.1 to 20 mm).
const CARBIDE_MAKER_STEEL: &[(f64, f64)] = &[
    (5.0, 0.10),
    (8.0, 0.15),
    (12.0, 0.20),
    (16.0, 0.20),
    (20.0, 0.25),
];

/// The same data in wrought aluminium.
const CARBIDE_MAKER_ALUMINIUM: &[(f64, f64)] = &[
    (5.0, 0.10),
    (8.0, 0.15),
    (12.0, 0.25),
    (16.0, 0.30),
    (20.0, 0.35),
];

/// The same data in brass and the free-cutting copper alloys.
const CARBIDE_MAKER_BRASS: &[(f64, f64)] = &[
    (5.0, 0.07),
    (8.0, 0.12),
    (12.0, 0.20),
    (16.0, 0.25),
    (20.0, 0.30),
];

/// A tool maker's miniature carbide drills for pre-hardened steel, 29 to 37
/// HRC, to 1/4 in.
const CARBIDE_MINIATURE_HARD: &[(f64, f64)] = &[(3.175, 0.079), (4.7625, 0.119), (6.35, 0.158)];

/// The same maker's for wrought aluminium.
const CARBIDE_MINIATURE_ALUMINIUM: &[(f64, f64)] =
    &[(3.175, 0.168), (6.35, 0.335), (9.525, 0.503), (12.7, 0.671)];

/// The same maker's for brass.
const CARBIDE_MINIATURE_BRASS: &[(f64, f64)] =
    &[(3.175, 0.134), (6.35, 0.268), (9.525, 0.402), (12.7, 0.536)];

/// A tool maker's carbide drill for aluminium.
const CARBIDE_ALUMINIUM_DRILL: &[(f64, f64)] =
    &[(3.0, 0.07), (6.5, 0.12), (9.5, 0.16), (14.0, 0.20)];

/// A tool supplier's data for solid carbide drills in aluminium.
const CARBIDE_SUPPLIER_ALUMINIUM: &[(f64, f64)] =
    &[(3.0, 0.08), (6.0, 0.12), (10.0, 0.20), (12.0, 0.24)];

/// The machine builder's coated carbide drill, wrought aluminium.
const CARBIDE_BUILDER_ALUMINIUM: &[(f64, f64)] =
    &[(3.0, 0.119), (6.0, 0.17), (10.0, 0.239), (12.0, 0.239)];

/// The German Copper Institute's monograph, carbide drills in free-cutting
/// brass, by bands of diameter.
const CARBIDE_DKI: &[(f64, f64)] = &[(5.0, 0.08), (8.0, 0.12), (12.0, 0.18), (16.0, 0.24)];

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
        drills: Drills {
            hss: ForDrill {
                speed: (15.2, 44.0),
                sources: &[HSS_BUILDER, HSS_MAKER_CARBON, HSS_SECOND_MILD],
            },
            carbide: ForDrill {
                speed: (80.0, 120.0),
                sources: &[CARBIDE_BUILDER_A, CARBIDE_MAKER_STEEL],
            },
        },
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
        drills: Drills {
            hss: ForDrill {
                speed: (12.2, 35.0),
                sources: &[HSS_BUILDER, HSS_MAKER_ALLOY],
            },
            carbide: ForDrill {
                speed: (70.0, 110.0),
                sources: &[CARBIDE_BUILDER_A, CARBIDE_MAKER_STEEL],
            },
        },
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
        drills: Drills {
            hss: ForDrill {
                speed: (9.1, 30.0),
                sources: &[HSS_BUILDER_REDUCED, HSS_MAKER_ALLOY, HSS_THIRD_ALLOY],
            },
            carbide: ForDrill {
                speed: (45.7, 100.0),
                sources: &[
                    CARBIDE_BUILDER_B,
                    CARBIDE_MAKER_STEEL,
                    CARBIDE_MINIATURE_HARD,
                ],
            },
        },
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
        drills: Drills {
            hss: ForDrill {
                speed: (9.1, 20.0),
                sources: &[HSS_BUILDER, HSS_MAKER_MOULD],
            },
            carbide: ForDrill {
                speed: (60.0, 80.0),
                sources: &[CARBIDE_BUILDER_B, CARBIDE_MAKER_STEEL],
            },
        },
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
        drills: Drills {
            hss: ForDrill {
                speed: (25.3, 93.0),
                sources: &[
                    HSS_BUILDER_ALUMINIUM,
                    HSS_MAKER_NON_FERROUS,
                    HSS_SECOND_NON_FERROUS,
                ],
            },
            carbide: ForDrill {
                speed: (70.0, 300.0),
                sources: &[
                    CARBIDE_MAKER_ALUMINIUM,
                    CARBIDE_ALUMINIUM_DRILL,
                    CARBIDE_SUPPLIER_ALUMINIUM,
                    CARBIDE_BUILDER_ALUMINIUM,
                    CARBIDE_MINIATURE_ALUMINIUM,
                ],
            },
        },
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
        drills: Drills {
            hss: ForDrill {
                speed: (24.4, 80.0),
                sources: &[HSS_MAKER_NON_FERROUS, HSS_SECOND_NON_FERROUS, HSS_DKI],
            },
            carbide: ForDrill {
                speed: (70.0, 300.0),
                sources: &[CARBIDE_MAKER_BRASS, CARBIDE_MINIATURE_BRASS, CARBIDE_DKI],
            },
        },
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
