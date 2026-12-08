//! The System library: twenty-three common router bits that every library has,
//! so a person can cut something before typing in a tool, and the common
//! tools for cutting metal on a mill.
//!
//! It is built here, not read from a file, and is never saved: the manager puts it
//! into the library as the folder [`SYSTEM`] when it loads the user's tools, and
//! [`super::Library::save`] takes it out again. It cannot be changed; a bit is
//! copied into the person's own folders to be changed, as a tool of their own
//! with an id of its own. Each bit's id is fixed, made from its name
//! ([`super::system_id`]), so a job that took one follows it.
//!
//! The bits are inch bits, as sold for hobby routers. Up-cut, down-cut and
//! compression bits are flat end mills, as tool makers' libraries have them;
//! which way the flutes lift the chips is in the name and description. Each bit
//! has a preset for each material it suits, saying the kind of material it is
//! for, its feed worked out from a conservative chip load, and a stepdown and
//! stepover from its diameter.
//!
//! The metal tools, solid carbide end mills, bull nose and
//! chamfer mills, HSS twist drills and spot drills, metric and inch, have what a real tool
//! of the size has, and no presets: a preset for a metal is worked out in
//! the job, for its stock's metal and the machine it names
//! ([`crate::presets`]), so that no library tool says a speed a machine
//! cannot turn or a depth its spindle cannot take ([decision 0083]).
//!
//! [decision 0083]: ../../../../docs/decisions/0083-metals.md

use camcraft_core::cutter::cutting::{feed_for, rpm_for};
use camcraft_core::job::{MaterialKind, Preset, ToolKind, ToolMaterial, ToolSpec};
use camcraft_core::load::metal::Metal;

use super::{Folder, MM_PER_INCH, system_id};
use crate::checks::thousands;

/// The System library's folder, at the top of the library.
pub const SYSTEM: &str = "System library";

/// Whether the folder at `path` is the System library or inside it.
pub fn is_system(path: &[String]) -> bool {
    path.first().is_some_and(|f| f == SYSTEM)
}

/// Put the System library into `root`.
pub fn add_system(root: &mut Folder) {
    root.folders.insert(SYSTEM.into(), system_library());
}

/// What a bit is cut in: each a preset, under its name, saying the kind of
/// material it is for, a job's own; sign foam is none of a job's kinds, and
/// its preset says none.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cut {
    name: &'static str,
    kind: Option<MaterialKind>,
    /// Chip load, in inches a tooth, for each size of bit, as [`Size`]
    /// orders them.
    chips: [f64; 4],
    /// How deep a pass goes, as a share of the bit's diameter.
    stepdown: f64,
}

const SOFTWOOD: Cut = Cut {
    name: "Softwood",
    kind: Some(MaterialKind::Softwood),
    chips: [0.0005, 0.0015, 0.0025, 0.004],
    stepdown: 0.5,
};

const HARDWOOD: Cut = Cut {
    name: "Hardwood",
    kind: Some(MaterialKind::Hardwood),
    chips: [0.0004, 0.001, 0.002, 0.003],
    stepdown: 0.25,
};

const MDF: Cut = Cut {
    name: "MDF / plywood",
    kind: Some(MaterialKind::Mdf),
    ..SOFTWOOD
};

const ACRYLIC: Cut = Cut {
    name: "Acrylic",
    kind: Some(MaterialKind::HardPlastic),
    chips: [0.002, 0.002, 0.004, 0.004],
    stepdown: 0.5,
};

const HDPE: Cut = Cut {
    name: "HDPE",
    kind: Some(MaterialKind::SoftPlastic),
    chips: [0.003, 0.003, 0.006, 0.006],
    stepdown: 0.5,
};

const ALUMINUM: Cut = Cut {
    name: "Aluminum",
    kind: Some(MaterialKind::Aluminium),
    chips: [0.0005, 0.0005, 0.001, 0.001],
    stepdown: 0.1,
};

/// Sign foam: half again softwood's chips, a pass the bit deep.
const FOAM: Cut = Cut {
    name: "Sign foam / HDU",
    kind: None,
    chips: [
        SOFTWOOD.chips[0] * 1.5,
        SOFTWOOD.chips[1] * 1.5,
        SOFTWOOD.chips[2] * 1.5,
        SOFTWOOD.chips[3] * 1.5,
    ],
    stepdown: 1.0,
};

const WOOD: [Cut; 3] = [SOFTWOOD, HARDWOOD, MDF];

impl Cut {
    /// Chip load, in inches a tooth, for a bit of size `size`.
    fn chip_load(self, size: Size) -> f64 {
        let i = match size {
            Size::Tiny => 0,
            Size::Small => 1,
            Size::Quarter => 2,
            Size::Large => 3,
        };
        self.chips.get(i).copied().unwrap_or_default()
    }
}

/// Which row of chip loads a bit reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Size {
    /// 1/16" and smaller.
    Tiny,
    /// 1/8", and the V-bits, which cut with little of their width.
    Small,
    /// 1/4" and 3/8": the 3/8" bits read the 1/4" row, the more
    /// conservative.
    Quarter,
    /// 1/2" and the surfacing bits.
    Large,
}

/// How a bit's passes are spaced.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Passes {
    /// A share of the diameter apart, as deep as the material allows.
    Across(f64),
    /// Surfacing: a share of the diameter apart, a fixed millimetres deep.
    Skim(f64, f64),
    /// V-carving: the depth and spacing follow the artwork.
    Carve,
}

/// One bit of the library.
struct Bit {
    name: &'static str,
    folder: &'static str,
    kind: ToolKind,
    /// Across, in inches.
    diameter: f64,
    /// Included angle, for a V-bit.
    angle: Option<f64>,
    /// Across the tip, in inches, for a V-bit with a flat.
    tip: f64,
    flutes: u32,
    /// In inches, as are the rest.
    shank: f64,
    flute_length: f64,
    overall: f64,
    rpm: u32,
    size: Size,
    passes: Passes,
    materials: &'static [Cut],
    comment: &'static str,
}

const END_MILLS: &str = "End mills";
const BALL: &str = "Ball";
const V_BITS: &str = "V-bits";
const SURFACING: &str = "Surfacing";

const UPCUT_SMALL: &[Cut] = &[SOFTWOOD, HARDWOOD, MDF, ACRYLIC, HDPE, FOAM];
const UPCUT: &[Cut] = &[SOFTWOOD, HARDWOOD, MDF, FOAM];
const O_FLUTE: &[Cut] = &[ACRYLIC, HDPE, ALUMINUM];
const CARVING: &[Cut] = &[SOFTWOOD, HARDWOOD, MDF, FOAM];

/// A flat end mill.
#[allow(clippy::too_many_arguments)]
const fn flat(
    name: &'static str,
    diameter: f64,
    flutes: u32,
    shank: f64,
    flute_length: f64,
    overall: f64,
    size: Size,
    materials: &'static [Cut],
    comment: &'static str,
) -> Bit {
    Bit {
        name,
        folder: END_MILLS,
        kind: ToolKind::Flat,
        diameter,
        angle: None,
        tip: 0.0,
        flutes,
        shank,
        flute_length,
        overall,
        rpm: if shank > 0.25 { 16000 } else { 18000 },
        size,
        passes: Passes::Across(0.4),
        materials,
        comment,
    }
}

/// A ball-nose bit.
const fn ball(
    name: &'static str,
    diameter: f64,
    shank: f64,
    flute_length: f64,
    overall: f64,
    size: Size,
    comment: &'static str,
) -> Bit {
    Bit {
        name,
        folder: BALL,
        kind: ToolKind::Ball,
        diameter,
        angle: None,
        tip: 0.0,
        flutes: 2,
        shank,
        flute_length,
        overall,
        rpm: if shank > 0.25 { 16000 } else { 18000 },
        size,
        passes: Passes::Across(0.1),
        materials: CARVING,
        comment,
    }
}

/// A V-bit on a 1/4" shank, its flutes as long as its cone.
const fn v_bit(
    name: &'static str,
    angle: f64,
    diameter: f64,
    tip: f64,
    comment: &'static str,
) -> Bit {
    Bit {
        name,
        folder: V_BITS,
        kind: ToolKind::Cone,
        diameter,
        angle: Some(angle),
        tip,
        flutes: 2,
        shank: 0.25,
        flute_length: 0.0,
        overall: 2.0,
        rpm: 18000,
        size: Size::Small,
        passes: Passes::Carve,
        materials: CARVING,
        comment,
    }
}

/// A surfacing bit, skimming 0.5 mm a pass.
const fn surfacing(
    name: &'static str,
    diameter: f64,
    shank: f64,
    flute_length: f64,
    overall: f64,
    comment: &'static str,
) -> Bit {
    Bit {
        name,
        folder: SURFACING,
        kind: ToolKind::Flat,
        diameter,
        angle: None,
        tip: 0.0,
        flutes: 2,
        shank,
        flute_length,
        overall,
        rpm: 16000,
        size: Size::Large,
        passes: Passes::Skim(0.6, 0.5),
        materials: &WOOD,
        comment,
    }
}

/// The bits, in tool-number order.
#[rustfmt::skip]
const BITS: [Bit; 23] = [
    flat("1/16 upcut", 0.0625, 2, 0.25, 0.1875, 1.5, Size::Tiny, UPCUT,
        "1/16\" up-cut spiral, 2 flute, for fine detail"),
    flat("1/8 upcut", 0.125, 2, 0.25, 0.5, 2.0, Size::Small, UPCUT_SMALL,
        "1/8\" up-cut spiral, 2 flute: lifts chips out of the cut"),
    flat("1/8 downcut", 0.125, 2, 0.25, 0.5, 2.0, Size::Small, &WOOD,
        "1/8\" down-cut spiral, 2 flute: a clean top edge"),
    flat("1/4 upcut", 0.25, 2, 0.25, 0.75, 2.5, Size::Quarter, UPCUT_SMALL,
        "1/4\" up-cut spiral, 2 flute: the everyday roughing bit"),
    flat("1/4 downcut", 0.25, 2, 0.25, 0.75, 2.5, Size::Quarter, &WOOD,
        "1/4\" down-cut spiral, 2 flute: a clean top edge, chips packed in the cut"),
    flat("1/4 compression", 0.25, 2, 0.25, 0.875, 2.5, Size::Quarter, &WOOD,
        "1/4\" compression spiral, 2 flute: clean top and bottom edges in sheet \
         goods, once cut deeper than its up-cut tip"),
    flat("1/8 O-flute", 0.125, 1, 0.25, 0.5, 2.0, Size::Small, O_FLUTE,
        "1/8\" single O-flute, for plastics and aluminum"),
    flat("1/4 O-flute", 0.25, 1, 0.25, 0.75, 2.5, Size::Quarter, O_FLUTE,
        "1/4\" single O-flute, for plastics and aluminum"),
    flat("1/2 upcut", 0.5, 2, 0.5, 1.25, 3.0, Size::Large, UPCUT,
        "1/2\" up-cut spiral, 2 flute, 1/2\" shank"),
    flat("1/2 compression", 0.5, 2, 0.5, 1.125, 3.0, Size::Large, &WOOD,
        "1/2\" compression spiral, 2 flute, 1/2\" shank: clean edges in sheet goods"),
    ball("1/32 ball", 0.03125, 0.25, 0.125, 1.5, Size::Tiny,
        "1/32\" ball nose, 2 flute, for the finest 3D detail"),
    ball("1/16 ball", 0.0625, 0.25, 0.25, 1.5, Size::Tiny,
        "1/16\" ball nose, 2 flute, for 3D finishing"),
    ball("1/8 ball", 0.125, 0.25, 0.5, 2.0, Size::Small,
        "1/8\" ball nose, 2 flute, for 3D finishing"),
    ball("1/4 ball", 0.25, 0.25, 0.75, 2.5, Size::Quarter,
        "1/4\" ball nose, 2 flute, for 3D roughing and large finishing"),
    v_bit("30° engraving", 30.0, 0.25, 0.005,
        "30° engraving bit, 0.005\" tip, 1/4\" shank: fine lettering"),
    v_bit("60° V-bit", 60.0, 0.5, 0.0,
        "60° V-bit, 1/2\" across, 1/4\" shank: V-carving and deep lettering"),
    v_bit("90° V-bit", 90.0, 0.5, 0.0,
        "90° V-bit, 1/2\" across, 1/4\" shank: V-carving, chamfers and signs"),
    v_bit("120° V-bit", 120.0, 0.5, 0.0,
        "120° V-bit, 1/2\" across, 1/4\" shank: shallow, wide lettering"),
    surfacing("1-inch surfacing", 1.0, 0.25, 0.25, 2.0,
        "1\" spoilboard surfacing bit, 1/4\" shank"),
    surfacing("2-inch surfacing", 2.0, 0.5, 0.375, 2.5,
        "2\" spoilboard surfacing bit, 1/2\" shank"),
    // Added after the first twenty, so their numbers stay as they were.
    flat("3/8 upcut", 0.375, 2, 0.375, 1.0, 3.0, Size::Quarter, UPCUT,
        "3/8\" up-cut spiral, 2 flute, 3/8\" shank: roughing deeper parts"),
    flat("3/8 downcut", 0.375, 2, 0.375, 1.0, 3.0, Size::Quarter, &WOOD,
        "3/8\" down-cut spiral, 2 flute, 3/8\" shank: a clean top edge"),
    ball("3/8 ball", 0.375, 0.375, 1.0, 3.0, Size::Quarter,
        "3/8\" ball nose, 2 flute, 3/8\" shank: 3D finishing of larger, deeper parts"),
];

/// The System library: its folders of bits, numbered T1 to T23, and of
/// metal tools after them.
pub fn system_library() -> Folder {
    let mut library = Folder::default();
    for (number, bit) in (1..).zip(&BITS) {
        library
            .folders
            .entry(bit.folder.to_string())
            .or_default()
            .tools
            .insert(bit.name.to_string(), tool(bit, number));
    }
    let after = u32::try_from(BITS.len()).unwrap_or(u32::MAX);
    for (number, metal) in (after + 1..).zip(metal_tools()) {
        let tool = metal.spec(number);
        library
            .folders
            .entry(metal.folder.to_string())
            .or_default()
            .tools
            .insert(metal.name, tool);
    }
    library
}

const METAL_END_MILLS: &str = "Metal end mills";
const METAL_BULL_NOSE: &str = "Metal bull nose";
const METAL_DRILLS: &str = "Metal drills";
const METAL_CHAMFER: &str = "Metal chamfer mills";
const METAL_SPOT_DRILLS: &str = "Metal spot drills";

/// How far a metal tool stands out of its holder beyond its flutes, in
/// millimetres: as short as it can be held, which is how a tool for metal
/// is held.
const METAL_CLEARANCE: f64 = 5.0;

/// A tool for metal: as a real tool of its size is made.
struct MetalTool {
    name: String,
    folder: &'static str,
    kind: ToolKind,
    /// In millimetres, as are the rest.
    diameter: f64,
    corner: f64,
    angle: Option<f64>,
    flutes: u32,
    flute_length: f64,
    shank: f64,
    overall: f64,
    material: ToolMaterial,
    centre_cutting: bool,
    comment: String,
}

/// A size of solid carbide end mill: across, flutes long, overall, shank,
/// in millimetres, and its name's size.
type MillSize = (f64, f64, f64, f64, &'static str);

/// Metric end mills, short series as DIN 6527 has them: shanks of 6 mm up
/// to 6 mm across, then of the tool's own size.
const METRIC_MILLS: [MillSize; 7] = [
    (3.0, 8.0, 57.0, 6.0, "3 mm"),
    (4.0, 11.0, 57.0, 6.0, "4 mm"),
    (5.0, 13.0, 57.0, 6.0, "5 mm"),
    (6.0, 13.0, 57.0, 6.0, "6 mm"),
    (8.0, 19.0, 63.0, 8.0, "8 mm"),
    (10.0, 22.0, 72.0, 10.0, "10 mm"),
    (12.0, 26.0, 83.0, 12.0, "12 mm"),
];

/// Inch end mills, as stocked: shanks of the tool's own size; in inches.
const INCH_MILLS: [MillSize; 6] = [
    (0.125, 0.5, 1.5, 0.125, "1/8 in"),
    (0.1875, 0.625, 2.0, 0.1875, "3/16 in"),
    (0.25, 0.75, 2.5, 0.25, "1/4 in"),
    (0.3125, 0.8125, 2.5, 0.3125, "5/16 in"),
    (0.375, 0.875, 2.5, 0.375, "3/8 in"),
    (0.5, 1.0, 3.0, 0.5, "1/2 in"),
];

/// Jobber-length twist drills: across, flutes long and overall, metric as
/// DIN 338 has them, in millimetres.
const METRIC_DRILLS: [(f64, f64, f64, &str); 7] = [
    (3.0, 33.0, 61.0, "3 mm"),
    (4.0, 43.0, 75.0, "4 mm"),
    (5.0, 52.0, 86.0, "5 mm"),
    (6.0, 57.0, 93.0, "6 mm"),
    (8.0, 75.0, 117.0, "8 mm"),
    (10.0, 87.0, 133.0, "10 mm"),
    (12.0, 101.0, 151.0, "12 mm"),
];

/// Inch jobber-length twist drills, in inches.
const INCH_DRILLS: [(f64, f64, f64, &str); 6] = [
    (0.125, 1.625, 2.75, "1/8 in"),
    (0.1875, 2.3125, 3.5, "3/16 in"),
    (0.25, 2.75, 4.0, "1/4 in"),
    (0.3125, 3.1875, 4.5, "5/16 in"),
    (0.375, 3.625, 5.0, "3/8 in"),
    (0.5, 4.5, 6.0, "1/2 in"),
];

/// Bull nose end mills, four flutes: the end mill of the size, its corner
/// in millimetres.
const BULL_NOSE: [(MillSize, f64, &str); 7] = [
    (METRIC_MILLS[3], 0.5, "r0.5"),
    (METRIC_MILLS[4], 0.5, "r0.5"),
    (METRIC_MILLS[5], 1.0, "r1"),
    (METRIC_MILLS[6], 1.0, "r1"),
    (INCH_MILLS[2], 0.02 * MM_PER_INCH, "r0.02 in"),
    (INCH_MILLS[4], 0.03 * MM_PER_INCH, "r0.03 in"),
    (INCH_MILLS[5], 0.03 * MM_PER_INCH, "r0.03 in"),
];

/// 90° chamfer mills, four flutes: across, shank, overall, in millimetres.
const CHAMFER_MILLS: [(f64, f64, f64, &str); 4] = [
    (6.0, 6.0, 50.0, "6 mm"),
    (12.0, 12.0, 75.0, "12 mm"),
    (
        0.25 * MM_PER_INCH,
        0.25 * MM_PER_INCH,
        2.0 * MM_PER_INCH,
        "1/4 in",
    ),
    (
        0.5 * MM_PER_INCH,
        0.5 * MM_PER_INCH,
        2.5 * MM_PER_INCH,
        "1/2 in",
    ),
];

/// Spot drills ([decision 0083] stage 7): across, point angle, flutes long
/// and overall, in millimetres, what they are made of, and their name's
/// size. Two makers' sizes: 6 and 10 mm at 20 and 25 mm of flute, 66 and
/// 89 mm long; 1/4 and 1/2 in at 17 and 25 mm, 70.1 and 102.1 mm. Both
/// sell 90° and 120° points in HSS, and carbide ones are as common; a
/// carbide spot drill is taken as long as an HSS one of its size.
///
/// [decision 0083]: ../../../../docs/decisions/0083-metals.md
const SPOT_DRILLS: [(f64, f64, f64, f64, ToolMaterial, &str); 8] = [
    (6.0, 90.0, 20.0, 66.0, ToolMaterial::Hss, "6 mm"),
    (10.0, 90.0, 25.0, 89.0, ToolMaterial::Hss, "10 mm"),
    (6.35, 90.0, 17.0, 70.1, ToolMaterial::Hss, "1/4 in"),
    (12.7, 90.0, 25.0, 102.1, ToolMaterial::Hss, "1/2 in"),
    (6.0, 120.0, 20.0, 66.0, ToolMaterial::Hss, "6 mm"),
    (6.35, 120.0, 17.0, 70.1, ToolMaterial::Hss, "1/4 in"),
    (6.0, 90.0, 20.0, 66.0, ToolMaterial::Carbide, "6 mm"),
    (6.35, 90.0, 17.0, 70.1, ToolMaterial::Carbide, "1/4 in"),
];

/// A size in millimetres as a comment says it.
fn mm_text(v: f64) -> String {
    let text = format!("{v:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The System library's tools for metal, in the order they are numbered.
fn metal_tools() -> Vec<MetalTool> {
    let mut out = Vec::new();
    let mills = METRIC_MILLS
        .iter()
        .map(|&m| (m, 1.0))
        .chain(INCH_MILLS.iter().map(|&m| (m, MM_PER_INCH)));
    for ((d, flute, overall, shank, size), scale) in mills {
        for flutes in [2, 3, 4] {
            let (d, flute, overall, shank) =
                (d * scale, flute * scale, overall * scale, shank * scale);
            out.push(MetalTool {
                name: format!("{size} {flutes}-flute end mill"),
                folder: METAL_END_MILLS,
                kind: ToolKind::Flat,
                diameter: d,
                corner: 0.0,
                angle: None,
                flutes,
                flute_length: flute,
                shank,
                overall,
                material: ToolMaterial::Carbide,
                centre_cutting: true,
                comment: format!(
                    "{size} solid carbide end mill, {flutes} flutes, centre cutting: {} mm of \
                     flute, {} mm shank, {} mm long. {}",
                    mm_text(flute),
                    mm_text(shank),
                    mm_text(overall),
                    match flutes {
                        2 => "Two flutes for aluminium and brass: room for their chips.",
                        3 => "Three flutes, for aluminium or steel.",
                        _ => "Four flutes for steel: stiffer, and more teeth for its small chips.",
                    }
                ),
            });
        }
    }
    for ((d, flute, overall, shank, size), corner, r) in BULL_NOSE {
        let scale = if size.ends_with("in") {
            MM_PER_INCH
        } else {
            1.0
        };
        let (d, flute, overall, shank) = (d * scale, flute * scale, overall * scale, shank * scale);
        out.push(MetalTool {
            name: format!("{size} bull nose {r}"),
            folder: METAL_BULL_NOSE,
            kind: ToolKind::Bullnose,
            diameter: d,
            corner,
            angle: None,
            flutes: 4,
            flute_length: flute,
            shank,
            overall,
            material: ToolMaterial::Carbide,
            centre_cutting: true,
            comment: format!(
                "{size} solid carbide bull nose end mill, 4 flutes, {} mm corner: roughing and \
                 3D work in steel and aluminium, its corner kinder to the edge than a sharp one.",
                mm_text(corner)
            ),
        });
    }
    let drills = METRIC_DRILLS
        .iter()
        .map(|&m| (m, 1.0))
        .chain(INCH_DRILLS.iter().map(|&m| (m, MM_PER_INCH)));
    for ((d, flute, overall, size), scale) in drills {
        let (d, flute, overall) = (d * scale, flute * scale, overall * scale);
        out.push(MetalTool {
            name: format!("{size} drill"),
            folder: METAL_DRILLS,
            kind: ToolKind::Drill,
            diameter: d,
            corner: 0.0,
            angle: Some(118.0),
            flutes: 2,
            flute_length: flute,
            shank: d,
            overall,
            material: ToolMaterial::Hss,
            centre_cutting: true,
            comment: format!(
                "{size} HSS twist drill, jobber length, 118° point: {} mm of flute, {} mm long.",
                mm_text(flute),
                mm_text(overall)
            ),
        });
    }
    for (d, shank, overall, size) in CHAMFER_MILLS {
        out.push(MetalTool {
            name: format!("{size} 90° chamfer mill"),
            folder: METAL_CHAMFER,
            kind: ToolKind::Cone,
            diameter: d,
            corner: 0.0,
            angle: Some(90.0),
            flutes: 4,
            flute_length: d / 2.0,
            shank,
            overall,
            material: ToolMaterial::Carbide,
            centre_cutting: false,
            comment: format!(
                "{size} solid carbide 90° chamfer mill, 4 flutes: chamfers and deburring along \
                 an edge. It does not cut at its centre: do not plunge it into material."
            ),
        });
    }
    for (d, angle, flute, overall, material, size) in SPOT_DRILLS {
        let made = match material {
            ToolMaterial::Hss => "HSS",
            ToolMaterial::Carbide => "solid carbide",
        };
        out.push(MetalTool {
            name: format!("{size} {angle:.0}° {} spot drill", material.name()),
            folder: METAL_SPOT_DRILLS,
            kind: ToolKind::Drill,
            diameter: d,
            corner: 0.0,
            angle: Some(angle),
            flutes: 2,
            flute_length: flute,
            shank: d,
            overall,
            material,
            centre_cutting: true,
            comment: format!(
                "{size} {made} spot drill, {angle:.0}° point: {} mm of flute, {} mm long. It \
                 starts a drill true: spot each hole with a drilling set to spot, as wide as the \
                 drill or a little wider to chamfer the hole too. Stiff and short, it is not for \
                 drilling deep. One maker runs its spot drills at about half its drills' speed \
                 and feed.",
                mm_text(flute),
                mm_text(overall)
            ),
        });
    }
    out
}

impl MetalTool {
    fn spec(&self, number: u32) -> ToolSpec {
        // Its speed as it starts, before a job works one out: the least any
        // source gives its material in mild steel, the most cautious; a
        // drill's, a drill's.
        let speed = Metal::of(MaterialKind::Steel, None).map_or(0.0, |m| {
            if self.kind == ToolKind::Drill {
                m.drill(self.material).speed.0
            } else {
                m.for_tool(self.material)
                    .speed
                    .map_or(0.0, |(least, _)| least)
            }
        });
        // Rounded down to a whole rev/min.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let rpm = rpm_for(self.diameter, speed).floor().clamp(1.0, 100_000.0) as u32;
        ToolSpec {
            id: Some(system_id(&self.name)),
            kind: self.kind,
            diameter: self.diameter,
            corner: self.corner,
            angle: self.angle,
            number,
            rpm,
            comment: self.comment.clone(),
            flutes: Some(self.flutes),
            flute_length: Some(self.flute_length),
            shank_diameter: Some(self.shank),
            overall_length: Some(self.overall),
            stickout: Some(self.flute_length + METAL_CLEARANCE),
            material: Some(self.material),
            centre_cutting: Some(self.centre_cutting),
            ..ToolSpec::default()
        }
    }
}

fn tool(bit: &Bit, number: u32) -> ToolSpec {
    let d = bit.diameter * MM_PER_INCH;
    // A cone's flutes run the length of the cone.
    let flute_length = match bit.angle {
        Some(a) => (bit.diameter - bit.tip) / 2.0 / (a.to_radians() / 2.0).tan(),
        None => bit.flute_length,
    };
    ToolSpec {
        id: Some(system_id(bit.name)),
        kind: bit.kind,
        diameter: d,
        angle: bit.angle,
        tip_diameter: bit.tip * MM_PER_INCH,
        number,
        rpm: bit.rpm,
        comment: bit.comment.into(),
        flutes: Some(bit.flutes),
        flute_length: Some(flute_length * MM_PER_INCH),
        shank_diameter: Some(bit.shank * MM_PER_INCH),
        overall_length: Some(bit.overall * MM_PER_INCH),
        // Half an inch of shank out of the collet beyond the flutes.
        stickout: Some((flute_length + 0.5) * MM_PER_INCH),
        material: Some(ToolMaterial::Carbide),
        presets: bit.materials.iter().map(|&m| preset(bit, m)).collect(),
        ..ToolSpec::default()
    }
}

fn preset(bit: &Bit, material: Cut) -> Preset {
    let d = bit.diameter * MM_PER_INCH;
    let fz = material.chip_load(bit.size);
    let feed = feed_for(fz * MM_PER_INCH, f64::from(bit.rpm), bit.flutes);
    let (stepdown, stepover) = match bit.passes {
        Passes::Across(over) => (Some(material.stepdown * d), Some(over * d)),
        Passes::Skim(over, down) => (Some(down), Some(over * d)),
        Passes::Carve => (None, None),
    };
    Preset {
        name: material.name.into(),
        material: material.kind,
        comment: format!(
            "{} in/tooth at {} rev/min: a conservative start for a hobby router; \
             adjust to your machine",
            inches(fz),
            thousands(u64::from(bit.rpm))
        ),
        rpm: Some(bit.rpm),
        feed: Some(feed),
        plunge_feed: Some(feed / 3.0),
        ramp_feed: None,
        stepdown,
        stepover,
        ..Preset::default()
    }
}

/// A chip load as a maker charts it: `0.00075`, not `0.0007500000000000001`.
fn inches(v: f64) -> String {
    let s = format!("{v:.5}");
    s.trim_end_matches('0').to_string()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9 * a.abs().max(b.abs()).max(1.0)
    }

    fn bit<'a>(lib: &'a Folder, folder: &str, name: &str) -> &'a ToolSpec {
        &lib.folders[folder].tools[name]
    }

    fn preset_names(tool: &ToolSpec) -> Vec<&str> {
        tool.presets.iter().map(|p| p.name.as_str()).collect()
    }

    /// What a new operation starts with given the 1/4" up-cut and each of
    /// its presets, or none, as the app makes one ([decision 0064]): adaptive
    /// cuts as deep as its flutes allow, three quarters of them, 14.2875 mm,
    /// whatever the preset; its load is the width at which that depth takes
    /// the cross-section of the preset's full-width cut, hardwood's a quarter
    /// of the tool deep where there is no preset, no more than 0.4 of the
    /// tool; and the preset's depth is what a lap of its slots and helixes
    /// takes, and the fine stepdown over a slope. A pocket, which is not held
    /// to a load, takes the preset's stepdown as before; a 2D adaptive keeps
    /// its 0.4 of the tool.
    ///
    /// [decision 0064]: ../../../../docs/decisions/0064-how-deep-and-how-wide-adaptive-cuts.md
    #[test]
    fn a_new_adaptive_operation_cuts_deep_at_the_presets_cross_section() {
        use camcraft_core::job::{Operation, StrategySpec};
        let lib = system_library();
        let tool = bit(&lib, END_MILLS, "1/4 upcut");
        let d = 6.35;
        let deep = 0.75 * 0.75 * 25.4;
        let fresh = |strategy: &str, preset: Option<&str>| {
            let s = StrategySpec::named(strategy).unwrap();
            let p = preset.map(|p| tool.preset(p).unwrap());
            let mut op = Operation::fresh("a", s, (Some("t".into()), Some(tool), p));
            assert!(op.work_out_expressions(Some(tool), 0.05).faults.is_empty());
            op
        };
        // Load by depth equal to the full-width cut's diameter by its depth,
        // to the micron the expression writes it to.
        for (preset, full) in [
            (None, d / 4.0),
            (Some("Hardwood"), d / 4.0),
            (Some("Softwood"), d / 2.0),
            (Some("MDF / plywood"), d / 2.0),
        ] {
            let op = fresh("adaptive", preset);
            assert!(close(op.passes.stepdown.unwrap(), deep), "{preset:?}");
            let load = d * full / deep;
            assert!(
                (op.passes.stepover - load).abs() < 1e-3,
                "{preset:?}: {} against {load}",
                op.passes.stepover
            );
            let ramp = op.linking.ramp_stepdown;
            assert_eq!(ramp.is_some(), preset.is_some(), "{preset:?}");
            if let Some(r) = ramp {
                assert!(close(r, full), "{preset:?}: {r}");
            }
            // Over a slope it comes back up no further apart than that.
            assert!(close(op.passes.fine_stepdown.unwrap(), full), "{preset:?}");
        }
        // Hardwood: 0.706 mm, a ninth of the tool, 14.29 mm deep.
        assert!((fresh("adaptive", Some("Hardwood")).passes.stepover - 0.706).abs() < 1e-3);
        // Foam's full-width cut is the tool deep: its width would be more
        // than adaptive's own 0.4 of the tool, which is the most.
        assert!(close(
            fresh("adaptive", Some("Sign foam / HDU")).passes.stepover,
            0.4 * d
        ));
        // A pocket keeps the preset's stepdown; a 2D adaptive its load.
        let pocket = fresh("pocket-clearing", Some("Hardwood"));
        assert!(close(pocket.passes.stepdown.unwrap(), d / 4.0));
        let flat = fresh("adaptive-2d", Some("Hardwood"));
        assert!(close(flat.passes.stepover, 0.4 * d) && flat.passes.stepdown.is_none());
        assert!(close(flat.linking.ramp_stepdown.unwrap(), d / 4.0));
        assert!(pocket.passes.fine_stepdown.is_none() && flat.passes.fine_stepdown.is_none());
    }

    #[test]
    fn every_system_bit_checks_clean() {
        for (folder, name, tool) in system_library().walk() {
            assert!(
                tool.check().is_empty(),
                "{}/{name}: {:?}",
                folder.join("/"),
                tool.check()
            );
        }
    }

    /// The twenty-three router bits keep their numbers, T1 to T23, and the
    /// seventy-one metal tools come after them: 39 end mills, 7 bull nose,
    /// 13 drills and 4 chamfer mills as before, T24 to T86, and 8 spot
    /// drills, T87 to T94.
    #[test]
    fn twenty_three_bits_numbered_once_each() {
        let lib = system_library();
        let numbers: BTreeSet<u32> = lib.walk().iter().map(|(_, _, t)| t.number).collect();
        assert_eq!(lib.count(), 23 + 71);
        assert_eq!(numbers, (1..=94).collect());
        for (folder, name, number) in [
            (END_MILLS, "1/16 upcut", 1),
            (SURFACING, "2-inch surfacing", 20),
            (BALL, "3/8 ball", 23),
            (METAL_END_MILLS, "3 mm 2-flute end mill", 24),
            (METAL_CHAMFER, "1/2 in 90° chamfer mill", 86),
            (METAL_SPOT_DRILLS, "6 mm 90° HSS spot drill", 87),
            (METAL_SPOT_DRILLS, "1/4 in 90° carbide spot drill", 94),
        ] {
            assert_eq!(bit(&lib, folder, name).number, number, "{name}");
        }
        assert_eq!(
            lib.folders.keys().collect::<Vec<_>>(),
            [
                "Ball",
                "End mills",
                "Metal bull nose",
                "Metal chamfer mills",
                "Metal drills",
                "Metal end mills",
                "Metal spot drills",
                "Surfacing",
                "V-bits"
            ]
        );
        let count = |f: &str| lib.folders[f].tools.len();
        assert_eq!(
            [
                METAL_END_MILLS,
                METAL_BULL_NOSE,
                METAL_DRILLS,
                METAL_CHAMFER,
                METAL_SPOT_DRILLS
            ]
            .map(count),
            [39, 7, 13, 4, 8]
        );
    }

    /// Each router bit's preset says the kind of material it is for, the
    /// job's own; sign foam's says none.
    #[test]
    fn each_preset_says_its_material() {
        let lib = system_library();
        let upcut = bit(&lib, END_MILLS, "1/4 upcut");
        let kinds: Vec<_> = upcut.presets.iter().map(|p| p.material).collect();
        assert_eq!(
            kinds,
            [
                Some(MaterialKind::Softwood),
                Some(MaterialKind::Hardwood),
                Some(MaterialKind::Mdf),
                Some(MaterialKind::HardPlastic),
                Some(MaterialKind::SoftPlastic),
                None
            ]
        );
        let o = bit(&lib, END_MILLS, "1/8 O-flute");
        assert_eq!(o.presets[2].material, Some(MaterialKind::Aluminium));
        assert!(
            lib.walk()
                .iter()
                .flat_map(|(_, _, t)| &t.presets)
                .all(|p| !p.worked_out && p.grade.is_none() && p.ramp_angle.is_none())
        );
    }

    /// The metal tools are as real tools of their size are made, and carry
    /// no presets: a metal's is worked out in the job. A 1/4 in four-flute
    /// end mill: 3/4 in of flute on a 1/4 in shank, 2 1/2 in long, centre
    /// cutting, 5 mm beyond its flutes out of the holder, its speed as it
    /// starts mild steel's least for carbide, 30 m/min, 1 503 rev/min.
    #[test]
    fn the_metal_tools_are_real_tools() {
        let lib = system_library();
        let t = bit(&lib, METAL_END_MILLS, "1/4 in 4-flute end mill");
        assert!(close(t.diameter, 6.35));
        assert!(close(t.flute_length.unwrap(), 19.05));
        assert!(close(t.shank_diameter.unwrap(), 6.35));
        assert!(close(t.overall_length.unwrap(), 63.5));
        assert!(close(t.stickout.unwrap(), 24.05));
        assert_eq!(t.centre_cutting, Some(true));
        assert_eq!(t.material, Some(ToolMaterial::Carbide));
        assert_eq!(t.rpm, 1503);
        let m = bit(&lib, METAL_END_MILLS, "3 mm 2-flute end mill");
        assert!(close(m.shank_diameter.unwrap(), 6.0));
        let drill = bit(&lib, METAL_DRILLS, "6 mm drill");
        assert_eq!(drill.kind, ToolKind::Drill);
        assert_eq!(drill.material, Some(ToolMaterial::Hss));
        assert_eq!(drill.angle, Some(118.0));
        // A drill starts at an HSS drill's least in mild steel, 15.2 m/min.
        assert_eq!(drill.rpm, 806);
        let spot = bit(&lib, METAL_SPOT_DRILLS, "1/2 in 90° HSS spot drill");
        assert_eq!(spot.kind, ToolKind::Drill);
        assert_eq!(spot.angle, Some(90.0));
        assert!(close(spot.diameter, 12.7));
        assert!(close(spot.flute_length.unwrap(), 25.0));
        assert!(close(spot.overall_length.unwrap(), 102.1));
        let carbide = bit(&lib, METAL_SPOT_DRILLS, "6 mm 90° carbide spot drill");
        assert_eq!(carbide.material, Some(ToolMaterial::Carbide));
        // A carbide drill's least in mild steel, 80 m/min: 4 244 rev/min.
        assert_eq!(carbide.rpm, 4244);
        let chamfer = bit(&lib, METAL_CHAMFER, "12 mm 90° chamfer mill");
        assert_eq!(chamfer.centre_cutting, Some(false));
        assert!(close(chamfer.flute_length.unwrap(), 6.0));
        let bull = bit(&lib, METAL_BULL_NOSE, "10 mm bull nose r1");
        assert!(close(bull.corner, 1.0));
        for f in [
            METAL_END_MILLS,
            METAL_BULL_NOSE,
            METAL_DRILLS,
            METAL_CHAMFER,
            METAL_SPOT_DRILLS,
        ] {
            for (name, t) in &lib.folders[f].tools {
                assert!(t.presets.is_empty(), "{name}");
                // Carbide drills in mild steel start faster than end mills.
                let most = if t.kind == ToolKind::Drill {
                    8500
                } else {
                    4000
                };
                assert!(t.rpm <= most, "{name}: {}", t.rpm);
                assert!(t.build().is_ok(), "{name}");
            }
        }
    }

    /// A 1/4" two-flute bit at 0.002 in a tooth and 18,000 rev/min feeds at
    /// 72 in/min.
    #[test]
    fn feeds_come_from_the_chip_load() {
        let lib = system_library();
        let tool = bit(&lib, END_MILLS, "1/4 downcut");
        let hard = tool.preset("Hardwood").unwrap();
        assert_eq!(hard.rpm, Some(18000));
        assert!(close(hard.feed.unwrap(), 72.0 * 25.4), "{:?}", hard.feed);
        assert!(close(hard.plunge_feed.unwrap(), 24.0 * 25.4));
        assert!(close(hard.stepdown.unwrap(), 0.0625 * 25.4));
        assert!(close(hard.stepover.unwrap(), 0.1 * 25.4));
        for (_, _, t) in lib.walk() {
            for p in &t.presets {
                let fz =
                    p.feed.unwrap() / (f64::from(p.rpm.unwrap()) * f64::from(t.flutes.unwrap()));
                assert!(fz > 0.0 && fz < 0.01 * 25.4, "{}: {fz}", p.name);
            }
        }
    }

    #[test]
    fn each_bit_has_the_materials_it_suits() {
        let lib = system_library();
        let wood = ["Softwood", "Hardwood", "MDF / plywood"];
        assert_eq!(preset_names(bit(&lib, END_MILLS, "1/4 compression")), wood);
        assert_eq!(
            preset_names(bit(&lib, END_MILLS, "1/4 upcut")),
            [
                "Softwood",
                "Hardwood",
                "MDF / plywood",
                "Acrylic",
                "HDPE",
                "Sign foam / HDU"
            ]
        );
        assert_eq!(
            preset_names(bit(&lib, END_MILLS, "1/8 O-flute")),
            ["Acrylic", "HDPE", "Aluminum"]
        );
        let v = bit(&lib, V_BITS, "90° V-bit");
        assert_eq!(
            preset_names(v),
            ["Softwood", "Hardwood", "MDF / plywood", "Sign foam / HDU"]
        );
        assert!(
            v.presets
                .iter()
                .all(|p| p.stepdown.is_none() && p.stepover.is_none())
        );
        let skim = bit(&lib, SURFACING, "1-inch surfacing");
        assert_eq!(preset_names(skim), wood);
        assert!(skim.presets.iter().all(|p| p.stepdown == Some(0.5)));
    }

    /// A V-bit's flutes run the length of its cone: a 90° bit 1/2" across is
    /// 1/4" tall.
    #[test]
    fn a_v_bit_is_as_tall_as_its_cone() {
        let lib = system_library();
        let v = bit(&lib, V_BITS, "90° V-bit");
        assert!(close(v.flute_length.unwrap(), 0.25 * 25.4));
        assert!(v.build().is_ok());
    }

    /// The 3/8" bits sit on 3/8" shanks, turn at 16,000 rev/min as the other
    /// bits on shanks over 1/4" do, and come after the first twenty.
    #[test]
    fn the_three_eighths_bits() {
        let lib = system_library();
        for (folder, name, number) in [
            (END_MILLS, "3/8 upcut", 21),
            (END_MILLS, "3/8 downcut", 22),
            (BALL, "3/8 ball", 23),
        ] {
            let tool = bit(&lib, folder, name);
            assert_eq!(tool.number, number, "{name}");
            assert!(close(tool.diameter, 9.525), "{name}");
            assert!(close(tool.shank_diameter.unwrap(), 9.525), "{name}");
            assert_eq!(tool.rpm, 16000, "{name}");
            assert!(tool.build().is_ok(), "{name}");
        }
        assert_eq!(bit(&lib, BALL, "3/8 ball").kind, ToolKind::Ball);
        assert_eq!(bit(&lib, BALL, "1/4 ball").rpm, 18000);
    }

    /// Every bit has a name none other has, and so an id none other has,
    /// made from it.
    #[test]
    fn every_bit_has_an_id_of_its_own() {
        let lib = system_library();
        let mut ids = std::collections::BTreeSet::new();
        for (_, name, tool) in lib.walk() {
            assert_eq!(tool.id.as_deref(), Some(system_id(name).as_str()));
            assert!(ids.insert(name.to_string()), "two bits called {name}");
        }
        assert_eq!(ids.len(), BITS.len() + metal_tools().len());
    }

    #[test]
    fn the_system_library_is_added_at_the_top() {
        let mut root = Folder::default();
        add_system(&mut root);
        assert_eq!(root.folders[SYSTEM], system_library());
        assert!(is_system(&[SYSTEM.into(), "Ball".into()]));
        assert!(!is_system(&["System library (mine)".into()]));
        assert!(!is_system(&[]));
    }

    #[test]
    fn chip_loads_read_as_charted() {
        assert_eq!(inches(0.0005 * 1.5), "0.00075");
        assert_eq!(inches(0.002), "0.002");
    }
}
