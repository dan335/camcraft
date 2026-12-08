//! Presets by material ([decision 0083], stage 4): which of a tool's presets
//! a new operation takes, and, where a tool has none for the stock's metal, a
//! preset worked out from the metal's table, the tool and the machine.
//!
//! **Which preset.** The tool's preset for the stock's material, a steel's
//! grade as taken on both sides ([`Preset::is_for`]); in a metal with none,
//! one worked out; in anything else, or where none can be worked out, the
//! tool's first as before, but in a metal only one that says no material:
//! a preset that says it is for another material is never taken for a metal.
//!
//! **A preset worked out** ([`work_out`]), for an end mill, a bull nose, a
//! ball or a chamfer mill:
//!
//! - **speed** from the least surface speed any source gives a tool of its
//!   material in the metal, held to the machine's spindle range where it
//!   says one;
//! - **width** a tenth of the tool ([`SIDE_SHARE`]), the narrowest side cut
//!   a source gives (the machine builder's cobalt sheet's);
//! - **feed** from the least chip any source gives a tooth at the tool's
//!   diameter, no thinner than an edge cuts ([`metal::THINNEST`]), thinned
//!   for that width ([`metal::thinned`]): at a tenth of the tool a tooth's
//!   chip is 0.6 of its chip load, so the chip load is the chip over 0.6;
//! - **depth**, how deep a full-width cut may go (what a preset's stepdown
//!   is), the metal's slot ([`metal::slot_depth`]) and no deeper than the
//!   flutes, cut back until the torque a full-width cut that deep asks at
//!   that feed is no more than [`TORQUE_SHARE`] of what the spindle has at
//!   that speed, where the machine says its power, and until it bends the
//!   tool no more than [`bend_limit`] for a cut that leaves stock;
//! - **ramp feed** the feed at which a full-width cut takes the same chip
//!   (the feed times the thinning), **plunge feed** a third of the feed, as
//!   camcraft's other presets and new operations have it, and **ramp angle**
//!   the metal's steepest ([`Metal::ramp`]).
//!
//! A tool that does not say what it is made of is taken as carbide, and one
//! that does not say its flutes as having one, the cautious end: its feed is
//! then no more than its chip for any number of flutes. Each is said.
//!
//! **A drill's preset** (stage 7):
//!
//! - **speed** from the least surface speed any source gives a drill of its
//!   material in the metal, held to the spindle's range as an end mill's;
//! - **feed a revolution** the least any source gives a drill of its
//!   diameter ([`metal::ForDrill::least`]), no thinner than an edge cuts:
//!   each of its two lips takes half of it, at the sine of half its point
//!   angle ([`drill_chip`]);
//! - cut back until the torque drilling asks ([`drill_torque`]) is no more
//!   than [`TORQUE_SHARE`] of what the spindle has at that speed, where the
//!   machine says its power, but never thinner than an edge cuts: where it
//!   would be, the comment says so and what it then asks;
//! - **feed down** that feed a revolution times the speed, which is the feed
//!   a drilling's holes are drilled at, and the feed the same; no stepdown
//!   (a hole's pecks are by its depth) and no ramp.
//!
//! A thread mill's preset is not worked out: its feed is its thread's.
//!
//! [decision 0083]: ../../../docs/decisions/0083-metals.md

use std::borrow::Cow;
use std::f64::consts::PI;

use camcraft_core::cutter::cutting::{feed_for, rpm_for, surface_speed};
use camcraft_core::job::{
    DRILL_POINT, Job, Machine, Material, Preset, ToolKind, ToolMaterial, ToolSpec,
};
use camcraft_core::load::metal::{self, Metal, thinned};
use camcraft_core::load::power::{
    Beam, Law, bend_limit, force, mean_chip, plunge_power, power, torque,
};

/// The share of the torque the spindle has at a preset's speed that a
/// worked-out preset's full-width cut may ask: half, leaving the rest for
/// what the mean leaves out, the rise as each tooth comes in, a corner a
/// pocket takes full width, and the force across the tool. camcraft's own
/// figure; the owner's to overrule.
pub const TORQUE_SHARE: f64 = 0.5;

/// How wide a worked-out preset's side cut is, as a share of the tool's
/// diameter: a tenth, the narrowest any source gives its chip at (the
/// machine builder's sheet for cobalt HSS end mills; its carbide sheets side
/// cut half the diameter wide).
pub const SIDE_SHARE: f64 = 0.1;

/// What is said of a machine that says its power but neither `rated_rpm` nor
/// `max_rpm`, after "which".
pub const POWER_NO_SPEED: &str =
    "says its power but not the speed it has it from, so nothing is held to its torque";

/// The machine a preset is worked out for: its name and what it says.
pub type ForMachine<'a> = Option<(&'a str, &'a Machine)>;

/// Why no preset can be worked out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NotWorked {
    /// The material is no metal: wood's presets come from charts, not from
    /// a table.
    NotMetal,
    /// The tool is of a kind not worked out: a thread mill.
    Kind(ToolKind),
    /// The tool's diameter is not above zero.
    Diameter,
    /// A drill's point angle is not between 0° and 180°.
    Point,
    /// Not even a full-width cut a hundredth of a millimetre deep is held
    /// to what set the depth: the tool cannot cut the metal as it is held.
    Depth(DepthBy),
}

impl std::fmt::Display for NotWorked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotMetal => f.write_str("presets are worked out for metals only"),
            Self::Kind(_) => f.write_str("a thread mill's preset is not worked out"),
            Self::Diameter => f.write_str("the tool has no diameter"),
            Self::Point => f.write_str("the drill's point angle is not between 0° and 180°"),
            Self::Depth(by) => {
                f.write_str("it cannot cut the metal: even a full-width cut 0.01 mm deep would ")?;
                match by {
                    DepthBy::Slot | DepthBy::Flutes => f.write_str("be deeper than its flutes"),
                    DepthBy::Torque(has) => write!(
                        f,
                        "ask more than half the {has:.2} N·m the spindle has at its speed"
                    ),
                    DepthBy::Bend(limit) => write!(
                        f,
                        "bend it more than {limit} mm at its stick-out: hold it shorter"
                    ),
                }
            }
        }
    }
}

/// What held a worked-out preset's speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Held {
    /// Nothing: the speed the metal wants, the machine turning it or not
    /// saying.
    No,
    /// The machine's fastest, in rev/min.
    Fastest(u32),
    /// The machine's slowest, in rev/min.
    Slowest {
        /// The machine's slowest, in rev/min.
        rpm: u32,
        /// Where that turns the tool faster than the most any source gives
        /// a tool of its material in the metal, that most, in m/min: the
        /// tool will not last.
        past_most: Option<f64>,
    },
}

/// What set a worked-out preset's full-width depth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DepthBy {
    /// The metal's slot, as deep as its sources slot.
    Slot,
    /// The tool's flutes, shorter than that.
    Flutes,
    /// The spindle's torque at its speed, in N·m: the depth asks no more
    /// than [`TORQUE_SHARE`] of it.
    Torque(f64),
    /// The tool's bend: no more than the limit, in millimetres.
    Bend(f64),
}

/// What set a worked-out tool's chip, or a drill's feed a revolution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FeedBy {
    /// The sources: the least they give at its diameter.
    Sources,
    /// An edge's thinnest chip: the sources give less at its diameter.
    Thinnest,
    /// The spindle's torque at its speed, in N·m: drilling asks no more than
    /// [`TORQUE_SHARE`] of it.
    Torque(f64),
    /// An edge's thinnest chip, though drilling then asks more than
    /// [`TORQUE_SHARE`] of the spindle's torque.
    ThinnestOverTorque {
        /// What the spindle has at the speed, in N·m.
        has: f64,
    },
}

/// How a worked-out drill's feed came about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drilled {
    /// Its point angle, in degrees: its own, or the common 118°.
    pub point: f64,
    /// The feed a revolution the sources give at its diameter, the least,
    /// in millimetres.
    pub wanted: f64,
    /// The feed a revolution taken, in millimetres: the feed down over the
    /// speed, both whole.
    pub per_rev: f64,
    /// What set it.
    pub by: FeedBy,
    /// The torque drilling asks at the feed taken, in N·m.
    pub asks: f64,
}

impl Drilled {
    /// The chip each lip takes at the feed taken, in millimetres
    /// ([`drill_chip`]).
    pub fn chip(&self) -> f64 {
        drill_chip(self.per_rev, self.point)
    }
}

/// How a worked-out milling cutter's chip and depth came about: an end
/// mill's, a bull nose's, a ball's or a chamfer mill's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Milled {
    /// Its flutes, as taken: one where it does not say.
    pub flutes: u32,
    /// Whether that was taken, the tool not saying.
    pub flutes_assumed: bool,
    /// The chip a tooth is to take, in millimetres.
    pub chip: f64,
    /// What set it: the sources, or, where they give less, an edge's
    /// thinnest chip.
    pub chip_by: FeedBy,
    /// How deep a full-width cut may go and what set that: none for a
    /// chamfer mill, which takes no depth.
    pub depth: Option<FullWidth>,
}

/// How deep a worked-out full-width cut goes, and why.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FullWidth {
    /// How deep it was to go before anything cut it back, in millimetres:
    /// the metal's slot, or the flutes where they are shorter.
    pub wanted: f64,
    /// What set the depth taken, the preset's stepdown.
    pub by: DepthBy,
}

/// What a worked-out preset's tool is, and what was worked out of it that a
/// tool of the other kind has not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cutter {
    /// A milling cutter: its flutes, its chip a tooth and its depth.
    Mill(Milled),
    /// A drill: its point and its feed a revolution.
    Drill(Drilled),
}

/// The chip each lip of a two-lipped drill with a point of `point` degrees
/// takes at `per_rev` millimetres a revolution: half the feed, thinned by
/// the sine of half the point.
pub fn drill_chip(per_rev: f64, point: f64) -> f64 {
    per_rev / 2.0 * (point / 2.0).to_radians().sin()
}

/// The torque, in N·m, a drill `d` millimetres across with a point of
/// `point` degrees asks drilling at `per_rev` millimetres a revolution at
/// `rpm` in a metal of cutting force `law`: as the run works out a plunge
/// (CC251), the power of its whole end, `π d² / 4`, going down at
/// `per_rev · rpm` mm/min with `kc` read at the chip [`drill_chip`], turned
/// at `rpm`. That is `kc · f · d² / 8000` at any speed, each lip cutting a
/// chip `f / 2` by `d / 2` at a mean radius `d / 4`. The point's chisel
/// edge, which pushes rather than cuts, is left out: it asks thrust, not
/// torque.
pub fn drill_torque(d: f64, per_rev: f64, point: f64, rpm: f64, law: Law) -> f64 {
    let end = PI * d * d / 4.0;
    let kc = law.kc(drill_chip(per_rev, point));
    torque(plunge_power(end, per_rev * rpm, kc), rpm)
}

/// What the machine says that a worked-out preset is held to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spindle {
    /// No machine was given.
    NoMachine,
    /// It says nothing of its spindle: neither its speeds nor its power.
    Silent,
    /// It says its speeds but not its power: the depth is not held to its
    /// torque.
    NoPower,
    /// It says its power but neither the speed it has all of it from nor
    /// its fastest, so no torque can be worked out from it: nothing is held
    /// to its torque.
    PowerNoSpeed,
    /// It says its power and a speed to rate it at.
    Says,
}

/// A preset worked out, and from what.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkedOut {
    /// The preset: its comment says from what.
    pub preset: Preset,
    /// The material it is for, its grade as taken.
    pub material: Material,
    /// What the tool is made of, as taken: carbide where it does not say.
    pub tool: ToolMaterial,
    /// Whether that was taken, the tool not saying.
    pub tool_assumed: bool,
    /// The surface speed the metal wants, in m/min: the least any source
    /// gives.
    pub speed: f64,
    /// The spindle speed that gives it, in rev/min, before the machine
    /// holds it.
    pub wanted_rpm: f64,
    /// What held the speed.
    pub held: Held,
    /// What the machine says.
    pub spindle: Spindle,
    /// Where the machine's fastest feed held the feed: the feed wanted and
    /// that fastest, in mm/min.
    pub feed_held: Option<(f64, f64)>,
    /// A milling cutter's chip and depth, or a drill's feed a revolution.
    pub cutter: Cutter,
}

/// What a preset worked out for `material` is called, as a person says it:
/// "Mild steel", "Aluminium".
pub fn material_preset_name(material: &Material) -> String {
    let name = material.name();
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_uppercase().collect::<String>() + chars.as_str()
    })
}

/// What a preset worked out for a new operation, and never kept in the
/// tool, is called: "Mild steel, worked out".
pub fn worked_name(material: &Material) -> String {
    format!("{}, worked out", material_preset_name(material))
}

/// `v` rounded down to a step of `step`.
fn down_to(v: f64, step: f64) -> f64 {
    (v / step + 1e-9).floor() * step
}

/// A whole number of rev/min, or of mm/min, rounded down.
fn whole(v: f64) -> f64 {
    (v + 1e-9).floor().max(0.0)
}

/// The fastest feed machine `m` may be asked for, in mm/min, where it says:
/// its own, or the slower of its X and Y top speeds ([`Machine::fastest_feed`]).
fn fastest_feed(m: Option<&Machine>) -> Option<f64> {
    let m = m?;
    m.fastest_feed.or_else(|| {
        m.motion
            .as_ref()
            .map(|s| s.top_speed[0].min(s.top_speed[1]))
    })
}

/// `feed`, in mm/min, held to the fastest machine `m` may be asked for: the
/// feed taken, and where it was held, the feed wanted and that fastest.
fn hold_feed(feed: f64, m: Option<&Machine>) -> (f64, Option<(f64, f64)>) {
    match fastest_feed(m) {
        Some(most) if feed > most => (whole(most), Some((feed, most))),
        _ => (feed, None),
    }
}

/// A whole spindle speed, rounded down and at least one.
// Rounded down and held to what a u32 takes first.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole_rpm(v: f64) -> u32 {
    whole(v).clamp(1.0, f64::from(u32::MAX)) as u32
}

/// Work out a preset for `tool` in `material`, on `machine` where one is
/// given (the module says how).
pub fn work_out(
    tool: &ToolSpec,
    material: Material,
    machine: ForMachine<'_>,
) -> Result<WorkedOut, NotWorked> {
    let metal = Metal::of(material.kind, material.grade).ok_or(NotWorked::NotMetal)?;
    if tool.kind == ToolKind::ThreadMill {
        return Err(NotWorked::Kind(tool.kind));
    }
    let d = tool.diameter;
    if !(d.is_finite() && d > 0.0) {
        return Err(NotWorked::Diameter);
    }
    let material = Material {
        grade: material.grade_taken(),
        ..Material::of(material.kind)
    };
    let made_of = ToolMaterial::taken(tool.material);
    if let Some(point) = tool.point_angle() {
        if !(point.is_finite() && point > 0.0 && point < 180.0) {
            return Err(NotWorked::Point);
        }
        return Ok(work_out_drill(tool, metal, material, made_of, machine));
    }
    let wants = metal.for_tool(made_of);
    let flutes = tool.flutes.filter(|&z| z > 0);
    let z = flutes.unwrap_or(1);
    let m = machine.map(|(_, m)| m);

    // Speed: the least the sources give, held to the spindle's range.
    let band = wants.speed.unwrap_or((0.0, f64::INFINITY));
    let speed = band.0;
    let (wanted_rpm, held, rpm) = turning(d, band, m);
    let n = f64::from(rpm);

    // Chip: the least the sources give, no thinner than an edge cuts,
    // thinned for the width.
    let (chip, chip_by) = match wants.least(d) {
        Some(least) if least >= metal::THINNEST => (least, FeedBy::Sources),
        _ => (metal::THINNEST, FeedBy::Thinnest),
    };
    let chamfer = tool.kind == ToolKind::Cone;
    let width = SIDE_SHARE * d;
    let thinning = if chamfer { 1.0 } else { thinned(width, d) };
    let (feed, feed_held) = hold_feed(whole(feed_for(chip / thinning, n, z)), m);

    let spindle = says(m, n);

    let (stepdown, stepover, depth) = if chamfer {
        (None, None, None)
    } else {
        // How deep a full-width cut may go: the metal's slot, no deeper
        // than the flutes, and then what the spindle and the tool take.
        let slot = metal::slot_depth(material.kind) * d;
        let flute = tool.flute_length();
        let (mut depth, mut by) = if flute < slot {
            (flute, DepthBy::Flutes)
        } else {
            (slot, DepthBy::Slot)
        };
        let started = depth;
        // A full-width cut a millimetre deep at this feed: what it asks,
        // and how far it bends the tool; both go as the depth.
        let law = Law {
            kc1: metal.kc1,
            mc: metal.mc,
        };
        let fz = feed / (n * f64::from(z));
        let asked = torque(power(d, 1.0, feed, law.kc(mean_chip(fz, PI))), n);
        if let Some(has) = m.and_then(|m| m.torque_at(n))
            && asked > 0.0
        {
            let most = TORQUE_SHARE * has / asked;
            if most < depth {
                depth = most;
                by = DepthBy::Torque(has);
            }
        }
        let limit = bend_limit(true, 0.0);
        let bent = Beam::of(tool).bend(force(asked, d));
        if bent > 0.0 && limit / bent < depth {
            depth = limit / bent;
            by = DepthBy::Bend(limit);
        }
        // Never a depth of nothing: a tool that cannot take a hundredth
        // cannot cut the metal so.
        let depth = down_to(depth, 0.01);
        if depth <= 0.0 {
            return Err(NotWorked::Depth(by));
        }
        (
            Some(depth),
            Some(down_to(width, 0.01)),
            Some(FullWidth {
                wanted: started,
                by,
            }),
        )
    };

    let mut worked = WorkedOut {
        preset: Preset {
            name: material_preset_name(&material),
            comment: String::new(),
            material: Some(material.kind),
            grade: material.grade,
            worked_out: true,
            rpm: Some(rpm),
            feed: Some(feed),
            plunge_feed: Some(whole(feed / 3.0)),
            ramp_feed: (!chamfer).then(|| whole(feed * thinning)),
            // A chamfer mill takes no depth, and so no ramp down to one.
            ramp_angle: (!chamfer).then_some(metal.ramp),
            stepdown,
            stepover,
            stock_to_leave: None,
        },
        material,
        tool: made_of,
        tool_assumed: tool.material.is_none(),
        speed,
        wanted_rpm,
        held,
        spindle,
        feed_held,
        cutter: Cutter::Mill(Milled {
            flutes: z,
            flutes_assumed: flutes.is_none(),
            chip,
            chip_by,
            depth,
        }),
    };
    worked.preset.comment = worked.from(tool, machine.map(|(name, _)| name));
    Ok(worked)
}

/// The spindle speed for a tool `d` across at `speed` m/min, the least of
/// its band, `most` the band's most, on machine `m`: the speed wanted, in
/// rev/min, what held it, and the whole speed taken.
fn turning(d: f64, (speed, most_speed): (f64, f64), m: Option<&Machine>) -> (f64, Held, u32) {
    let wanted_rpm = rpm_for(d, speed);
    let mut held = Held::No;
    let mut n = wanted_rpm;
    if let Some(most) = m.and_then(|m| m.max_rpm)
        && n > f64::from(most)
    {
        n = f64::from(most);
        held = Held::Fastest(most);
    }
    if let Some(least) = m.and_then(|m| m.min_rpm)
        && n < f64::from(least)
    {
        n = f64::from(least);
        held = Held::Slowest {
            rpm: least,
            past_most: (surface_speed(d, n) > most_speed).then_some(most_speed),
        };
    }
    (wanted_rpm, held, whole_rpm(n))
}

/// What machine `m` says of its spindle at `n` rev/min.
fn says(m: Option<&Machine>, n: f64) -> Spindle {
    match m {
        None => Spindle::NoMachine,
        Some(m) if m.power.is_some() && m.torque_at(n).is_some() => Spindle::Says,
        Some(m) if m.power.is_some() => Spindle::PowerNoSpeed,
        Some(m) if m.min_rpm.is_some() || m.max_rpm.is_some() => Spindle::NoPower,
        Some(_) => Spindle::Silent,
    }
}

/// Work out a preset for drill `tool`, made of `made_of`, in `metal`
/// (the module says how).
fn work_out_drill(
    tool: &ToolSpec,
    metal: &Metal,
    material: Material,
    made_of: ToolMaterial,
    machine: ForMachine<'_>,
) -> WorkedOut {
    let d = tool.diameter;
    let wants = metal.drill(made_of);
    let m = machine.map(|(_, m)| m);
    let point = tool.point_angle().unwrap_or(DRILL_POINT);

    let speed = wants.speed.0;
    let (wanted_rpm, held, rpm) = turning(d, wants.speed, m);
    let n = f64::from(rpm);
    let spindle = says(m, n);
    let law = Law {
        kc1: metal.kc1,
        mc: metal.mc,
    };

    // The thinnest feed a revolution at which each lip still cuts.
    let thinnest = metal::THINNEST / drill_chip(1.0, point);
    let wanted = wants.least(d).unwrap_or(0.0);
    let (mut per_rev, mut by) = if wanted < thinnest {
        (thinnest, FeedBy::Thinnest)
    } else {
        (wanted, FeedBy::Sources)
    };
    let asked = drill_torque(d, per_rev, point, n, law);
    if let Some(has) = m.and_then(|m| m.torque_at(n))
        && asked > TORQUE_SHARE * has
    {
        // Torque goes as the feed to the power 1 − mc.
        let most = per_rev * (TORQUE_SHARE * has / asked).powf(1.0 / (1.0 - metal.mc));
        if most < thinnest {
            per_rev = thinnest;
            by = FeedBy::ThinnestOverTorque { has };
        } else {
            per_rev = most;
            by = FeedBy::Torque(has);
        }
    }
    // A whole mm/min: down, but never under the thinnest chip. Taken up to
    // it from a feed cut back for the torque, it asks more than the share.
    let down = whole(per_rev * n);
    let feed = down.max((thinnest * n - 1e-9).ceil());
    let asks = drill_torque(d, feed / n, point, n, law);
    if feed > down
        && let Some(has) = m.and_then(|m| m.torque_at(n))
        && asks > TORQUE_SHARE * has
    {
        by = FeedBy::ThinnestOverTorque { has };
    }
    let (feed, feed_held) = hold_feed(feed, m);
    let per_rev = feed / n;
    let asks = drill_torque(d, per_rev, point, n, law);

    let mut worked = WorkedOut {
        preset: Preset {
            name: material_preset_name(&material),
            comment: String::new(),
            material: Some(material.kind),
            grade: material.grade,
            worked_out: true,
            rpm: Some(rpm),
            feed: Some(feed),
            plunge_feed: Some(feed),
            ramp_feed: None,
            ramp_angle: None,
            stepdown: None,
            stepover: None,
            stock_to_leave: None,
        },
        material,
        tool: made_of,
        tool_assumed: tool.material.is_none(),
        speed,
        wanted_rpm,
        held,
        spindle,
        feed_held,
        cutter: Cutter::Drill(Drilled {
            point,
            wanted,
            per_rev,
            by,
            asks,
        }),
    };
    worked.preset.comment = worked.from(tool, machine.map(|(name, _)| name));
    worked
}

/// A length in millimetres as a line says it: to a thousandth, no trailing
/// noughts.
fn mm(v: f64) -> String {
    format!("{} mm", crate::say::trimmed(v, 3))
}

impl WorkedOut {
    /// What it was worked out from, in a few plain sentences: what a
    /// worked-out preset's comment says.
    fn from(&self, tool: &ToolSpec, machine: Option<&str>) -> String {
        let d = tool.diameter;
        match &self.cutter {
            Cutter::Mill(mill) => self.mill_comment(mill, tool, machine),
            Cutter::Drill(drill) => self.drill_comment(drill, d, machine),
        }
    }

    /// The milling cutter's figures, where it is one.
    pub fn mill(&self) -> Option<&Milled> {
        match &self.cutter {
            Cutter::Mill(m) => Some(m),
            Cutter::Drill(_) => None,
        }
    }

    /// The drill's figures, where it is one.
    pub fn drill(&self) -> Option<&Drilled> {
        match &self.cutter {
            Cutter::Drill(d) => Some(d),
            Cutter::Mill(_) => None,
        }
    }

    /// What a worked-out milling cutter's preset was worked out from.
    fn mill_comment(&self, mill: &Milled, tool: &ToolSpec, machine: Option<&str>) -> String {
        let d = tool.diameter;
        let mut out = Vec::new();
        let flutes = if mill.flutes == 1 {
            "one flute".to_string()
        } else {
            format!("{} flutes", mill.flutes)
        };
        let on = self.on_machine(machine, "depth");
        out.push(format!(
            "Worked out by camcraft for {} and a {} tool with {flutes}, {on}.",
            self.material.name(),
            self.tool.name()
        ));
        if self.tool_assumed {
            out.push(format!(
                "The tool does not say what it is made of: taken as {}.",
                self.tool.name()
            ));
        }
        if mill.flutes_assumed {
            out.push(
                "It does not say its flutes: taken as one, so the feed is no more than the chip \
                 whatever it has; say them for a feed that suits it."
                    .into(),
            );
        }
        out.push(self.speed_line(d, "tool"));
        let rpm = self.preset.rpm.unwrap_or(0);
        let feed = self.preset.feed.unwrap_or(0.0);
        let fz = feed / (f64::from(rpm.max(1)) * f64::from(mill.flutes));
        let from = if mill.chip_by == FeedBy::Thinnest {
            format!(
                "the thinnest at which its edges cut, the sources giving less at {}",
                mm(d)
            )
        } else {
            format!("the least the sources give at {}", mm(d))
        };
        match self.preset.stepover {
            Some(width) => out.push(format!(
                "Chip {}, {from}, at {} wide, a tenth of the tool: {} a tooth.",
                mm(mill.chip),
                mm(width),
                mm(fz)
            )),
            None => out.push(format!(
                "A chamfer mill: its speed at its full diameter, its chip {} a tooth, {from}; no \
                 depth or width.",
                mm(fz)
            )),
        }
        out.extend(self.feed_held_line());
        if let (Some(depth), Some(FullWidth { wanted, by })) = (self.preset.stepdown, mill.depth) {
            out.push(match by {
                DepthBy::Slot => format!(
                    "A full-width cut {} deep, as deep as the sources slot {}.",
                    mm(depth),
                    self.material.name()
                ),
                DepthBy::Flutes => {
                    format!("A full-width cut {} deep, the flutes' length.", mm(depth))
                }
                DepthBy::Torque(has) => format!(
                    "A full-width cut {} deep, cut back from {} so it asks no more than half \
                     the {has:.2} N·m the spindle has at that speed.",
                    mm(depth),
                    mm(wanted)
                ),
                DepthBy::Bend(limit) => format!(
                    "A full-width cut {} deep, cut back from {} so it bends the tool, {} out of \
                     its holder, no more than {}.",
                    mm(depth),
                    mm(wanted),
                    mm(tool.stickout()),
                    mm(limit)
                ),
            });
        }
        if let Some(angle) = self.preset.ramp_angle {
            out.push(format!("Ramps at {angle:.0}° at most."));
        }
        out.join(" ")
    }

    /// On what machine it was worked out, and what of the machine held
    /// nothing, as the comment's first sentence ends: `bounded` is what the
    /// spindle's torque holds, an end mill's depth or a drill's feed.
    fn on_machine(&self, machine: Option<&str>, bounded: &str) -> String {
        match (machine, self.spindle) {
            (None, _) | (_, Spindle::NoMachine) => format!(
                "with no machine: the speed is not held to a spindle's range nor the {bounded} \
                 to its torque"
            ),
            (Some(m), Spindle::Silent) => format!(
                "on machine '{m}', which says nothing of its spindle: the speed is not held to \
                 its range nor the {bounded} to its torque"
            ),
            (Some(m), Spindle::NoPower) => format!(
                "on machine '{m}', which does not say its power: the {bounded} is not held to \
                 its torque"
            ),
            (Some(m), Spindle::PowerNoSpeed) => format!("on machine '{m}', which {POWER_NO_SPEED}"),
            (Some(m), Spindle::Says) => format!("on machine '{m}'"),
        }
    }

    /// What its speed is and what held it, in a sentence, the tool called
    /// `what`: a tool or a drill.
    fn speed_line(&self, d: f64, what: &str) -> String {
        let rpm = self.preset.rpm.unwrap_or(0);
        let at = surface_speed(d, f64::from(rpm));
        match self.held {
            Held::No => format!(
                "Speed {:.0} m/min, the least the sources give: {rpm} rev/min.",
                self.speed
            ),
            Held::Fastest(most) => format!(
                "Speed {:.0} m/min, the least the sources give, is {:.0} rev/min: held to the \
                 machine's fastest, {most}, {at:.0} m/min.",
                self.speed, self.wanted_rpm
            ),
            Held::Slowest {
                rpm: least,
                past_most: None,
            } => format!(
                "Speed {:.0} m/min, the least the sources give, is {:.0} rev/min: held to the \
                 machine's slowest, {least}, {at:.0} m/min, faster than the metal wants.",
                self.speed, self.wanted_rpm
            ),
            Held::Slowest {
                rpm: least,
                past_most: Some(most),
            } => format!(
                "Speed {:.0} m/min, the least the sources give, is {:.0} rev/min: held to the \
                 machine's slowest, {least}, {at:.0} m/min, past the most the sources give, \
                 {most:.0} m/min: a {} {what} will not last in {} at this machine's slowest \
                 speed.",
                self.speed,
                self.wanted_rpm,
                self.tool.name(),
                self.material.name()
            ),
        }
    }

    /// What held its feed to the machine's fastest, in a sentence, where it
    /// was.
    fn feed_held_line(&self) -> Option<String> {
        let (wanted, most) = self.feed_held?;
        Some(format!(
            "Its feed, {wanted:.0} mm/min, is held to the machine's fastest feed, {most:.0} \
             mm/min, so each edge takes a thinner chip than that."
        ))
    }

    /// What a worked-out drill's preset was worked out from.
    fn drill_comment(&self, drill: &Drilled, d: f64, machine: Option<&str>) -> String {
        let mut out = Vec::new();
        let on = self.on_machine(machine, "feed");
        out.push(format!(
            "Worked out by camcraft for {} and a {} drill with a {:.0}° point, {on}.",
            self.material.name(),
            self.tool.name(),
            drill.point
        ));
        if self.tool_assumed {
            out.push(format!(
                "The drill does not say what it is made of: taken as {}.",
                self.tool.name()
            ));
        }
        out.push(self.speed_line(d, "drill"));
        let feed = self.preset.plunge_feed.unwrap_or(0.0);
        let per_rev = |v: f64| format!("{v:.3} mm a revolution");
        out.push(match drill.by {
            FeedBy::Sources => format!(
                "Feed {}, the least the sources give at {}: {feed:.0} mm/min.",
                per_rev(drill.per_rev),
                mm(d)
            ),
            FeedBy::Thinnest => format!(
                "Feed {}, the thinnest at which its edges cut, the sources giving less at {}: \
                 {feed:.0} mm/min.",
                per_rev(drill.per_rev),
                mm(d)
            ),
            FeedBy::Torque(has) => format!(
                "Feed {}, cut back from {}, the least the sources give at {}, so drilling asks \
                 no more than half the {has:.2} N·m the spindle has at that speed: {feed:.0} \
                 mm/min.",
                per_rev(drill.per_rev),
                per_rev(drill.wanted),
                mm(d)
            ),
            FeedBy::ThinnestOverTorque { has } => format!(
                "Feed {}, the thinnest at which its edges cut: {feed:.0} mm/min. To ask no more \
                 than half the {has:.2} N·m the spindle has at that speed it would have to feed \
                 thinner than an edge cuts, so it asks {:.2} N·m, more than half: a smaller \
                 drill first, opened out after, is kinder to the spindle.",
                per_rev(drill.per_rev),
                drill.asks
            ),
        });
        out.extend(self.feed_held_line());
        if !matches!(drill.by, FeedBy::ThinnestOverTorque { .. }) && self.spindle == Spindle::Says {
            out.push(format!("Drilling asks {:.2} N·m.", drill.asks));
        }
        out.join(" ")
    }
}

/// Why a new operation took the preset it took.
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    /// It is the tool's preset for the stock's material.
    ForMaterial,
    /// It was worked out: the tool has none for the stock's metal.
    WorkedOut(Box<WorkedOut>),
    /// It is the tool's first: none is for the stock's material, or the
    /// stock does not say its material.
    First,
}

/// The preset a new operation takes, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Took<'a> {
    /// The preset.
    pub preset: Cow<'a, Preset>,
    /// Why.
    pub why: Why,
}

/// The preset a new operation with `tool` in `material` on `machine` takes
/// (the module says which), none where it takes none.
pub fn choose<'a>(
    tool: &'a ToolSpec,
    material: Option<Material>,
    machine: ForMachine<'_>,
) -> Option<Took<'a>> {
    if let Some(m) = material
        && let Some(p) = tool.presets.iter().find(|p| p.is_for(&m))
    {
        return Some(Took {
            preset: Cow::Borrowed(p),
            why: Why::ForMaterial,
        });
    }
    match material.filter(|m| m.kind.is_metal()) {
        Some(m) => {
            if let Ok(worked) = work_out(tool, m, machine) {
                let mut preset = worked.preset.clone();
                preset.name = worked_name(&m);
                return Some(Took {
                    preset: Cow::Owned(preset),
                    why: Why::WorkedOut(Box::new(worked)),
                });
            }
            // Never a preset that says it is for something else.
            tool.presets
                .iter()
                .find(|p| p.material.is_none())
                .map(|p| Took {
                    preset: Cow::Borrowed(p),
                    why: Why::First,
                })
        }
        None => tool.presets.first().map(|p| Took {
            preset: Cow::Borrowed(p),
            why: Why::First,
        }),
    }
}

/// The preset of `tool` called `name`, in `material` on `machine`: the
/// tool's own, or the one worked out for the stock's metal
/// ([`worked_name`]), which no tool keeps.
pub fn named<'a>(
    tool: &'a ToolSpec,
    name: &str,
    material: Option<Material>,
    machine: ForMachine<'_>,
) -> Option<Cow<'a, Preset>> {
    if let Some(p) = tool.preset(name) {
        return Some(Cow::Borrowed(p));
    }
    let m = material.filter(|m| m.kind.is_metal())?;
    (name == worked_name(&m))
        .then(|| work_out(tool, m, machine).ok())
        .flatten()
        .map(|w| {
            Cow::Owned(Preset {
                name: name.to_string(),
                ..w.preset
            })
        })
}

/// The presets of `tool` a person may choose from in `material` on
/// `machine`: its own, and after them, in a metal it has none for, the one
/// worked out.
pub fn offered<'a>(
    tool: &'a ToolSpec,
    material: Option<Material>,
    machine: ForMachine<'_>,
) -> Vec<Cow<'a, Preset>> {
    let mut out: Vec<Cow<'a, Preset>> = tool.presets.iter().map(Cow::Borrowed).collect();
    if let Some(Took {
        preset,
        why: Why::WorkedOut(_),
    }) = choose(tool, material, machine)
    {
        out.push(preset);
    }
    out
}

/// The material and the machine a new operation in setup `index` of `job`
/// is made for: its first stock's material, and the machine of the first NC
/// program that writes the setup.
pub fn made_in(job: &Job, index: usize) -> (Option<Material>, ForMachine<'_>) {
    let Some(setup) = job.setups.get(index) else {
        return (None, None);
    };
    let material = setup
        .stocks
        .first()
        .and_then(|s| job.stock(s))
        .and_then(|s| s.material);
    let machine = job
        .first_machine(index)
        .and_then(|name| job.machines.get_key_value(name))
        .map(|(n, m)| (n.as_str(), m));
    (material, machine)
}

/// What an operation's panel says of the preset operation `op` took, with
/// `tool` in `material` on `machine`: which, and why. Of one worked out, it
/// is worked out again for the tool, the stock and the machine as they are
/// now, and where the operation's own spindle speed or feeds differ from
/// that, it says so. None where it names none.
pub fn took_line(
    tool: &ToolSpec,
    op: &camcraft_core::job::Operation,
    material: Option<Material>,
    machine: ForMachine<'_>,
) -> Option<String> {
    let name = op.preset.as_deref()?;
    let Some(p) = tool.preset(name) else {
        if let Some(m) = material.filter(|m| m.kind.is_metal())
            && name == worked_name(&m)
        {
            return Some(match work_out(tool, m, machine) {
                Ok(w) => {
                    let now = &w.preset;
                    let speed = now
                        .rpm
                        .is_some_and(|r| r != op.passes.rpm.unwrap_or(tool.rpm));
                    let feeds = [
                        (now.feed, op.passes.feed),
                        (now.plunge_feed, op.linking.plunge_feed),
                    ]
                    .into_iter()
                    .any(|(now, own)| now.is_some_and(|f| (f - own).abs() > 0.01));
                    let differs = match (speed, feeds) {
                        (false, false) => "",
                        (true, false) => ", but the operation's own spindle speed differs",
                        (false, true) => ", but the operation's own feeds differ",
                        (true, true) => ", but the operation's own spindle speed and feeds differ",
                    };
                    format!(
                        "Its values were worked out for {}, the tool having no preset for it. As \
                         the tool, the stock and the machine are now, it works out to this{differs}. \
                         {}",
                        m.name(),
                        now.comment
                    )
                }
                Err(why) => format!("Preset '{name}' cannot be worked out now: {why}."),
            });
        }
        return Some(format!(
            "Its values were copied from preset '{name}', which the tool no longer has."
        ));
    };
    let first = tool.presets.first().is_some_and(|f| f.name == p.name);
    Some(match (material, p.for_material()) {
        (Some(m), _) if p.is_for(&m) => format!(
            "Its values were copied from preset '{name}', the tool's for {}, the stock's \
             material.",
            m.name()
        ),
        (Some(m), Some(theirs)) => format!(
            "Its values were copied from preset '{name}', which is for {}, not the stock's {}.",
            theirs.name(),
            m.name()
        ),
        (None, Some(theirs)) => format!(
            "Its values were copied from preset '{name}', for {}: the stock does not say its \
             material.",
            theirs.name()
        ),
        (Some(m), None) if first && !tool.presets.iter().any(|q| q.is_for(&m)) => format!(
            "Its values were copied from preset '{name}', the tool's first: none of its presets \
             is for {}.",
            m.name()
        ),
        (None, None) if first => format!(
            "Its values were copied from preset '{name}', the tool's first: the stock does not \
             say its material."
        ),
        _ => format!("Its values were copied from preset '{name}'."),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
