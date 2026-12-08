//! The power and torque each move asks of the spindle, and how far it bends
//! the tool, in a metal ([decision 0083]): from what the chip reading already
//! has, the arc the side is in material over, how deep the material stands
//! above the tip and the speed along the move, and the metal's specific
//! cutting force.
//!
//! - **The mean chip** over the arc a tooth is in material, `hm = fz (1 −
//!   cos φs) / φs`, `φs` the side's arc of engagement read from the material
//!   (`cos φs = 1 − 2 ae / D`): what kc1 and mc are fitted with.
//! - **The specific cutting force** `kc = kc1 · hm^(−mc)`, from the metal's
//!   table ([`super::metal`]).
//! - **Power** `Pc = ae · ap · vf · kc / (60 · 10⁶)` kW, `ae = D (1 − cos φs)
//!   / 2` the width the arc gives, `ap` the depth read and `vf` the speed
//!   there; **torque** `Pc · 30 000 / (π n)` N·m.
//! - **The force on the tool's side** is the mean tangential force at its
//!   edge, `2 Mc / D`, the one force the law gives. The radial force, for
//!   which no source here gives a figure, is left out, and so is the rise and
//!   fall about the mean as each tooth comes in and goes out.
//! - **The bend** at the tip, that force taken at the tip, as a cantilever of
//!   the tool's stick-out: its fluted part a rod [`FLUTED_CORE`] of its
//!   diameter across, the cautious end of what a tool maker's course gives,
//!   and its shank above, its stiffness carbide's or HSS's.
//!
//! A move whose side met no material cuts with its end alone: going straight
//! down, a plunge, its power is that of as much of the tool's end as is in
//! the cut ([`plunge_power`]), at the speed down, with no force to the side:
//! a flat end's whole, `π D² / 4`, and a point's or a ball's only as wide as
//! the material reaches up it, so a spot drill spotting narrower than itself
//! asks what a drill the spot's width asks; any other, as a ball's finishing
//! a gentle slope, takes a skin, and is not worked out ([`Power::unworked`]).
//!
//! Wood has no power here. The one figure found for wood, its cutting force
//! from its density (decision 0061), spans three times from along the grain to
//! across it, a factor of one and a half more between species, holds no law
//! for how the force rises as the chip thins, and needs a density most
//! stocks do not give: a power from it would not be one a person could act
//! on.
//!
//! [decision 0083]: ../../../../docs/decisions/0083-metals.md

use std::f64::consts::PI;

use super::chips::{Place, Unknown, speed_at};
use super::engagement::Engagement;
use super::metal::Metal;
use crate::job::{Material, ToolMaterial, ToolSpec};
use crate::path::motion::Planned;
use crate::path::toolpath::{MoveKind, Toolpath};

/// How a metal's specific cutting force rises as the chip thins: `kc = kc1 ·
/// h^(−mc)`, in N/mm², `h` the mean chip in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Law {
    /// The specific cutting force for a chip 1 mm thick, in N/mm².
    pub kc1: f64,
    /// How fast it rises as the chip thins.
    pub mc: f64,
}

/// The thinnest chip the law is read at, in millimetres: a micron. A chip
/// thinner still is nothing a tooth cuts, and the law, read at nothing, is
/// endless.
const LEAST_CHIP: f64 = 0.001;

impl Law {
    /// The law of what `material` is, where it is a metal: its kind's and
    /// grade's kc1 and mc, a steel that does not say taken as mild. None for
    /// wood, a board or a plastic, or a stock that does not say.
    pub fn of(material: Option<Material>) -> Option<Self> {
        let m = material?;
        let metal = Metal::of(m.kind, m.grade)?;
        Some(Self {
            kc1: metal.kc1,
            mc: metal.mc,
        })
    }

    /// The specific cutting force at a mean chip `h` millimetres thick, in
    /// N/mm².
    pub fn kc(&self, h: f64) -> f64 {
        self.kc1 * h.max(LEAST_CHIP).powf(-self.mc)
    }
}

/// The mean chip a tooth takes over the arc it is in material, `arc`
/// radians from where it enters to where it leaves, its chip load `fz`, in
/// millimetres: `fz (1 − cos φs) / φs`, a tooth's chip at each angle `φ`
/// being `fz sin φ`. A tenth of the diameter wide it is 0.31 `fz`, half 0.64,
/// and in a slot `2 fz / π`, 0.64 too. Nothing where the arc is nothing.
pub fn mean_chip(fz: f64, arc: f64) -> f64 {
    let arc = arc.clamp(0.0, PI);
    if arc <= 0.0 {
        return 0.0;
    }
    fz * (1.0 - arc.cos()) / arc
}

/// How wide a cut is whose side is in material over `arc` radians, with a
/// tool `diameter` across, in millimetres: `D (1 − cos φs) / 2`, all of it
/// across a slot.
pub fn width(arc: f64, diameter: f64) -> f64 {
    diameter * (1.0 - arc.clamp(0.0, PI).cos()) / 2.0
}

/// The power a cut `ae` wide and `ap` deep, in millimetres, at `vf` mm/min
/// takes in a material whose specific cutting force there is `kc` N/mm², in
/// kW: `ae · ap · vf · kc / (60 · 10⁶)`.
pub fn power(ae: f64, ap: f64, vf: f64, kc: f64) -> f64 {
    ae * ap * vf * kc / 60.0e6
}

/// The power a tool's end takes going straight down at `vf` mm/min with
/// `area` square millimetres of it in the cut, where the specific cutting
/// force there is `kc` N/mm², in kW: `A · vf · kc / (60 · 10⁶)`. A drill's
/// whole end, `π D² / 4`, fed `f` a revolution at `n` rev/min, asks a tool
/// maker's drilling power, `f · vc · D · kc / 240 000`.
pub fn plunge_power(area: f64, vf: f64, kc: f64) -> f64 {
    area * vf * kc / 60.0e6
}

/// The torque `power` kW takes at `rpm`, in N·m: `P · 30 000 / (π n)`.
/// Nothing at rest.
pub fn torque(power: f64, rpm: f64) -> f64 {
    if rpm <= 0.0 {
        return 0.0;
    }
    power * 30_000.0 / (PI * rpm)
}

/// The mean force at the edge of a tool `diameter` millimetres across that
/// `torque` N·m turns against, in newtons: `2 Mc / D`.
pub fn force(torque: f64, diameter: f64) -> f64 {
    if diameter <= 0.0 {
        return 0.0;
    }
    2000.0 * torque / diameter
}

/// The share of a tool's diameter its fluted part is taken as across, as a
/// rod it bends as: a tool maker's course takes it as 0.7 to 0.8 of the
/// diameter, and the thinner, which bends more, is taken.
pub const FLUTED_CORE: f64 = 0.7;

/// How stiff solid carbide is, its Young's modulus, in N/mm²: about 600 GPa.
pub const CARBIDE_STIFFNESS: f64 = 600_000.0;

/// How stiff high-speed steel is, in N/mm²: about 207 GPa.
pub const HSS_STIFFNESS: f64 = 207_000.0;

/// How far a tool may bend at its tip, in millimetres, cutting a pass that
/// leaves stock for a later one: 0.025 mm. No tool maker's or handbook's
/// limit was found; this is camcraft's own figure, a publisher of cutting
/// figures' judgement taken, and it waits on the owner (decision 0083).
pub const ROUGHING_BEND: f64 = 0.025;

/// How far a tool may bend at its tip, in millimetres, in an operation that
/// leaves stock for a later one (`leaves_stock`), [`ROUGHING_BEND`], or else
/// one that cuts to the part, the job's `tolerance`: a finish bent further
/// leaves the wall that far from where it is drawn.
pub fn bend_limit(leaves_stock: bool, tolerance: f64) -> f64 {
    if leaves_stock {
        ROUGHING_BEND
    } else {
        tolerance
    }
}

/// A tool as a beam held at the holder's face and pushed at its tip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beam {
    /// How far it sticks out of its holder, tip to holder face, in
    /// millimetres.
    pub stickout: f64,
    /// Whether that is taken, the tool not saying
    /// ([`ToolSpec::assumed_stickout`]).
    pub stickout_assumed: bool,
    /// How far from the tip it is thinner than its shank, in millimetres: its
    /// flutes, or to its shoulder where it says one further up; no more than
    /// its stick-out.
    pub fluted: f64,
    /// How thick its fluted part is taken as, in millimetres:
    /// [`FLUTED_CORE`] of its diameter.
    pub core: f64,
    /// Its shank's diameter, in millimetres.
    pub shank: f64,
    /// What it is made of: carbide where it does not say.
    pub material: ToolMaterial,
    /// Whether that is taken, the tool not saying.
    pub material_assumed: bool,
}

impl Beam {
    /// `tool` as a beam.
    pub fn of(tool: &ToolSpec) -> Self {
        let stickout = tool.stickout();
        let shoulder = tool
            .shoulder_length
            .filter(|l| l.is_finite() && *l > 0.0)
            .unwrap_or(0.0);
        Self {
            stickout,
            stickout_assumed: !tool.stickout.is_some_and(|l| l.is_finite() && l > 0.0),
            fluted: tool.flute_length().max(shoulder).min(stickout),
            core: FLUTED_CORE * tool.diameter,
            shank: tool.shank_diameter(),
            material: ToolMaterial::taken(tool.material),
            material_assumed: tool.material.is_none(),
        }
    }

    /// How stiff it is, its Young's modulus, in N/mm².
    pub fn stiffness(&self) -> f64 {
        match self.material {
            ToolMaterial::Carbide => CARBIDE_STIFFNESS,
            ToolMaterial::Hss => HSS_STIFFNESS,
        }
    }

    /// How far it bends at its tip pushed there sideways with `force`
    /// newtons, in millimetres: a cantilever `L` long, its stretch from the
    /// tip `Lf` long a rod `d` across and the rest its shank `ds`,
    /// `δ = F / (3 E) · (Lf³ / I(d) + (L³ − Lf³) / I(ds))`, `I(d) = π d⁴ / 64`
    /// (`F L³ / (3 E I)` where it is all one rod).
    pub fn bend(&self, force: f64) -> f64 {
        let second_moment = |d: f64| PI * d.powi(4) / 64.0;
        let (l, lf) = (self.stickout, self.fluted.min(self.stickout));
        let (thin, thick) = (second_moment(self.core), second_moment(self.shank));
        if thin <= 0.0 || thick <= 0.0 {
            return 0.0;
        }
        force / (3.0 * self.stiffness()) * (lf.powi(3) / thin + (l.powi(3) - lf.powi(3)) / thick)
    }
}

/// How long something is at each figure, on steps each a hundredth more than
/// the last from a least: as close as a reading of it is worth, kept in a
/// few hundred numbers however long an operation.
#[derive(Debug, Clone, Default, PartialEq)]
struct Spread {
    /// The least the first step past the zeroth starts at.
    least: f64,
    /// Seconds at each step: the zeroth at the least and under.
    steps: Vec<f64>,
}

/// How much more each step of a [`Spread`] is than the last.
const SPREAD_STEP: f64 = 1.01;

/// How many steps a [`Spread`] has at most: past the last, a figure counts in
/// it. From the least up 1.01⁴⁰⁰⁰ is 10¹⁷ times as much.
const SPREAD_STEPS: usize = 4000;

impl Spread {
    fn from(least: f64) -> Self {
        Self {
            least,
            steps: Vec::new(),
        }
    }

    /// The step `v` falls in.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn step(&self, v: f64) -> usize {
        if v <= self.least {
            return 0;
        }
        // Held to the steps before it is made whole, so a figure past the
        // last, an endless one too, counts in the last: at least one and at
        // most the last, so whole.
        let last = (SPREAD_STEPS - 1) as f64;
        let k = ((v / self.least).ln() / SPREAD_STEP.ln()).floor() + 1.0;
        k.max(1.0).min(last) as usize
    }

    /// A figure the middle of step `k` stands for.
    fn figure(&self, k: usize) -> f64 {
        if k == 0 {
            return self.least;
        }
        #[allow(clippy::cast_precision_loss)]
        let e = k as f64 - 0.5;
        self.least * SPREAD_STEP.powf(e)
    }

    fn add(&mut self, v: f64, seconds: f64) {
        let k = self.step(v);
        if self.steps.len() <= k {
            self.steps.resize(k + 1, 0.0);
        }
        if let Some(s) = self.steps.get_mut(k) {
            *s += seconds;
        }
    }

    /// The figure half the time is at or under: nothing where there is no
    /// time.
    fn middle(&self) -> Option<f64> {
        let all: f64 = self.steps.iter().sum();
        if all <= 0.0 {
            return None;
        }
        let mut so_far = 0.0;
        for (k, s) in self.steps.iter().enumerate() {
            so_far += s;
            if so_far >= all / 2.0 {
                return Some(self.figure(k));
            }
        }
        self.steps.len().checked_sub(1).map(|k| self.figure(k))
    }

    /// How long the figure is past `limit`, to the hundredth of it a step
    /// is: the step `limit` falls in and those above, so that a figure past
    /// it is never left out.
    fn over(&self, limit: f64) -> f64 {
        let k = self.step(limit);
        self.steps.iter().skip(k).sum()
    }
}

/// What one move asks of the spindle and the tool.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MovePower {
    /// The most power it asks, in kW: nothing where none was worked out.
    pub power: f64,
    /// The most its tool bends at the tip, in millimetres.
    pub bend: f64,
    /// How long it is in material with its power worked out, in seconds.
    pub seconds: f64,
}

/// What an operation asks of the spindle and the tool, move by move and in
/// all.
#[derive(Debug, Clone, PartialEq)]
pub struct Power {
    /// The material's law of the cutting force.
    pub law: Law,
    /// Its tool, as a beam.
    pub beam: Beam,
    /// Its spindle speed, in rev/min.
    pub rpm: f64,
    /// Its tool's diameter, in millimetres.
    pub diameter: f64,
    moves: Vec<MovePower>,
    /// How long it is in material with its power worked out, in seconds.
    pub seconds: f64,
    /// How long it is in material cutting with its end alone, not going
    /// straight down, where its power is not worked out: a skin a ball or a
    /// corner takes off a gentle slope.
    pub unworked: f64,
    /// The most power it asks, in kW, and where.
    pub most: Option<Place>,
    /// The most its tool bends, in millimetres, and where.
    pub most_bend: Option<Place>,
    by_power: Spread,
    by_bend: Spread,
}

/// The least power a [`Power`]'s spread tells apart, in kW: a watt.
const LEAST_POWER: f64 = 0.001;

/// The least bend a [`Power`]'s spread tells apart, in millimetres: a
/// hundredth of a micron.
const LEAST_BEND: f64 = 1.0e-5;

impl Power {
    /// What `path`, which met what `met` says, asks, its spindle at `rpm`,
    /// at the speeds a machine reaches along it as `planned`, or where none
    /// is given at the feeds asked, in a material cutting as `law` says, its
    /// tool `beam`.
    pub fn of(
        path: &Toolpath,
        met: &Engagement,
        rpm: u32,
        planned: Option<&Planned>,
        (law, beam): (Law, Beam),
    ) -> Result<Self, Unknown> {
        let flutes = met.flutes.filter(|&f| f > 0).ok_or(Unknown::Flutes)?;
        if rpm == 0 {
            return Err(Unknown::Spindle);
        }
        let n = f64::from(rpm);
        let teeth = n * f64::from(flutes);
        let d = met.diameter;
        let mut out = Self {
            law,
            beam,
            rpm: n,
            diameter: d,
            moves: Vec::with_capacity(path.len()),
            seconds: 0.0,
            unworked: 0.0,
            most: None,
            most_bend: None,
            by_power: Spread::from(LEAST_POWER),
            by_bend: Spread::from(LEAST_BEND),
        };
        for (i, (from, m)) in path.steps().enumerate() {
            let Some(from) = from else {
                out.moves.push(MovePower::default());
                continue;
            };
            let e = met.met(i);
            let length = m.length(from);
            let arc = f64::from(e.arc).clamp(0.0, PI);
            let depth = f64::from(e.depth);
            // Straight down, with nothing across: a plunge.
            let plunge = matches!(m.kind, MoveKind::Linear)
                && m.to.z < from.z
                && (m.to - from).truncate().length() <= 1.0e-9;
            let samples = f64::from(e.samples().max(1));
            let share = length / samples;
            let mut this = MovePower::default();
            for (j, lead) in (0u32..).zip(met.leads(i)) {
                let Some(lead) = lead else {
                    continue;
                };
                let t = (f64::from(j) + 0.5) / samples;
                let Some(v) = speed_at(planned, i, m, t) else {
                    continue;
                };
                let fz = v / teeth;
                let seconds = share / v * 60.0;
                let (p, bend) = if arc > 0.0 && depth > 0.0 {
                    let p = power(width(arc, d), depth, v, law.kc(mean_chip(fz, arc)));
                    (p, beam.bend(force(torque(p, n), d)))
                } else if plunge {
                    // The end's chip is the feed along its normal, the
                    // reading's; of the end, only what the material reaches.
                    let kc = law.kc(fz * lead);
                    (plunge_power(met.end_in_cut(depth), v, kc), 0.0)
                } else {
                    out.unworked += seconds;
                    continue;
                };
                this.seconds += seconds;
                out.seconds += seconds;
                out.by_power.add(p, seconds);
                out.by_bend.add(bend, seconds);
                if p > this.power {
                    this.power = p;
                }
                if bend > this.bend {
                    this.bend = bend;
                }
                let at = |value| Place {
                    at: i,
                    point: m.point_at(from, t),
                    value,
                };
                if out.most.is_none_or(|w| p > w.value) {
                    out.most = Some(at(p));
                }
                if bend > 0.0 && out.most_bend.is_none_or(|w| bend > w.value) {
                    out.most_bend = Some(at(bend));
                }
            }
            out.moves.push(this);
        }
        Ok(out)
    }

    /// Each move's, as the path has its moves.
    pub fn moves(&self) -> &[MovePower] {
        &self.moves
    }

    /// The torque `power` kW takes at its spindle speed, in N·m.
    pub fn torque(&self, power: f64) -> f64 {
        torque(power, self.rpm)
    }

    /// The most torque it asks, in N·m.
    pub fn most_torque(&self) -> Option<f64> {
        self.most.map(|p| self.torque(p.value))
    }

    /// The power half its time worked out asks or less, in kW, to a
    /// hundredth of itself.
    pub fn typical(&self) -> Option<f64> {
        self.by_power.middle()
    }

    /// How long it asks more power than `power` kW, in seconds, to a
    /// hundredth of it: none where it never asks more.
    pub fn seconds_over(&self, power: f64) -> f64 {
        if self.most.is_none_or(|m| m.value <= power) {
            return 0.0;
        }
        self.by_power.over(power)
    }

    /// How long its tool bends more than `bend` millimetres, in seconds, to
    /// a hundredth of it: none where it never bends further.
    pub fn seconds_bent_over(&self, bend: f64) -> f64 {
        if self.most_bend.is_none_or(|m| m.value <= bend) {
            return 0.0;
        }
        self.by_bend.over(bend)
    }
}

#[cfg(test)]
mod spread_tests {
    use super::{SPREAD_STEPS, Spread};

    /// A figure past the last step counts in the last, however far past: an
    /// infinite one too, never wrapped round to the first.
    #[test]
    fn past_the_last_step_is_the_last() {
        let spread = Spread::from(0.01);
        assert_eq!(spread.step(0.01), 0);
        assert_eq!(spread.step(1e300), SPREAD_STEPS - 1);
        assert_eq!(spread.step(f64::MAX), SPREAD_STEPS - 1);
        assert_eq!(spread.step(f64::INFINITY), SPREAD_STEPS - 1);
    }
}
