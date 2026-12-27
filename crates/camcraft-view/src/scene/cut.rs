//! What the tool did on each move, as the run read it: kept with the move for
//! the readout under the playhead, the path's colours, and what is worked out
//! of a cut or cuts later ([decision 0056]).
//!
//! Kept small, in `f32`, as the material is: a program has hundreds of
//! thousands of moves, and each keeps a [`Cut`] beside it.
//!
//! [decision 0056]: ../../../../docs/decisions/0056-what-the-tool-did-in-the-app.md

use camcraft_job::Machine;
use camcraft_job::chip_window::{State, Window};
use camcraft_toolpath::load::power::{Beam, Law, Power};
use camcraft_toolpath::load::{ByState, Chips, Engagement, Meeting, Place, STATES, Unknown};

/// Whether a move met material, as the run read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Contact {
    /// The run did not read what its tool met.
    #[default]
    Unread,
    /// It met none.
    Air,
    /// It met material.
    Material,
}

/// What the tool did on one move.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Cut {
    /// Whether it met material.
    pub contact: Contact,
    /// The fastest the machine goes along it, in mm/min, where the setup's
    /// machine says how it moves.
    pub reached: Option<f32>,
    /// Its largest chip, in millimetres, where it met material and its chips
    /// can be worked out.
    pub chip: Option<f32>,
    /// How long it is in material with its chip below, inside and above the
    /// window, in seconds, thinnest first ([`STATES`]).
    pub by_state: [f32; 3],
    /// How far above the tip the material it met reached, at most, in
    /// millimetres.
    pub depth: f32,
    /// The side's arc of engagement, at most, in radians: π across a slot,
    /// nothing where the side met no material.
    pub arc: f32,
    /// How deep the material stood where the cut was full width, in
    /// millimetres: nothing where it never was.
    pub full_width_depth: f32,
    /// How much material the simulator took on it, in cubic millimetres.
    pub removed: f32,
    /// The share of it in material, by its samples: what its time in
    /// material is counted from where its chips are not known.
    pub share: f32,
    /// What the stretch it is in takes a minute, in cubic millimetres
    /// (`removal_rates`): nothing in air.
    pub rate: f32,
    /// The most power it asks of the spindle, in kW, in a metal, where it was
    /// worked out ([`camcraft_toolpath::load::power`]).
    pub power: Option<f32>,
    /// The most it bends its tool at the tip, in millimetres, where its power
    /// was worked out: nothing going straight down.
    pub bend: Option<f32>,
    /// How it meets the stock's grain, most of it, where the stock gives one
    /// and it finishes a surface ([`camcraft_toolpath::load::GrainReading`]).
    pub grain: Option<Meeting>,
}

/// The least time in material a removal rate is taken over, in seconds.
///
/// The simulator lowers whole cells, each by the first move to reach it: what
/// a move takes is known to within the cells round its ends, a cubic
/// millimetre or so. Over a move of a few microseconds, as a corner or a
/// planner's step makes, one such cell reads as hundreds of cubic
/// centimetres a minute (600 on the example's roughing, whose most is 36).
/// So a rate is taken over consecutive moves in material lasting this long,
/// in which those cells are a small part of what is taken.
pub const RATE_OVER: f64 = 0.25;

/// The stretches removal rates are taken over, of one operation's `moves`,
/// the first starting `start` seconds into the program: its moves in
/// material in order, a stretch closing once it has lasted [`RATE_OVER`],
/// and what is left at the end joining the last; moves in air between them
/// are left out of its time, as they are of its volume. Each as its moves'
/// places, what they took and how long they took.
pub fn stretches(moves: &[crate::scene::Segment], start: f64) -> Vec<(Vec<usize>, f64, f64)> {
    let mut stretches: Vec<(Vec<usize>, f64, f64)> = Vec::new();
    let mut open: (Vec<usize>, f64, f64) = (Vec::new(), 0.0, 0.0);
    let mut at = start;
    for (k, s) in moves.iter().enumerate() {
        let seconds = s.moving(at);
        at = s.ends_at;
        if s.cut.contact != Contact::Material {
            continue;
        }
        open.0.push(k);
        open.1 += f64::from(s.cut.removed);
        open.2 += seconds;
        if open.2 >= RATE_OVER {
            stretches.push(std::mem::take(&mut open));
        }
    }
    if !open.0.is_empty() {
        match stretches.last_mut() {
            Some(last) => {
                last.0.extend(open.0);
                last.1 += open.1;
                last.2 += open.2;
            }
            None => stretches.push(open),
        }
    }
    stretches
}

/// Give each move in material of one operation, `moves`, the first starting
/// `start` seconds into the program, its stretch's removal rate
/// ([`stretches`]).
pub fn removal_rates(moves: &mut [crate::scene::Segment], start: f64) {
    for (ks, removed, seconds) in stretches(moves, start) {
        #[allow(clippy::cast_possible_truncation)]
        let rate = if seconds > 0.0 {
            (removed / seconds * 60.0) as f32
        } else {
            0.0
        };
        for k in ks {
            if let Some(s) = moves.get_mut(k) {
                s.cut.rate = rate;
            }
        }
    }
}

impl Cut {
    /// Move `i` of an operation's path: what `met` says it met, where the run
    /// read it, with its chips from `chips` and its power from `power`, where
    /// they could be worked out, and the fastest its machine goes on it,
    /// `reached`, where the setup's machine says how it moves.
    // Each figure is kept in `f32`, as the material is; a move's samples
    // are a few hundred at most.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn of(
        i: usize,
        met: Option<&Engagement>,
        (chips, power): (Option<&Chips>, Option<&Power>),
        reached: Option<f64>,
    ) -> Self {
        let mut cut = Cut {
            reached: reached.filter(|v| v.is_finite()).map(|v| v as f32),
            ..Cut::default()
        };
        let Some(met) = met else {
            return cut;
        };
        let m = met.met(i);
        cut.removed = m.removed;
        if !m.engaged() {
            cut.contact = Contact::Air;
            return cut;
        }
        cut.contact = Contact::Material;
        cut.depth = m.depth;
        cut.arc = m.arc;
        cut.full_width_depth = m.full_width_depth;
        let cutting = met.leads(i).filter(Option::is_some).count();
        cut.share = (cutting as f32 / m.samples().max(1) as f32).min(1.0);
        if let Some(c) = chips.and_then(|c| c.moves().get(i)) {
            cut.chip = Some(c.largest as f32);
            cut.by_state = STATES.map(|s| c.by_state.of(s) as f32);
        }
        if let Some(p) = power
            .and_then(|p| p.moves().get(i))
            .filter(|p| p.seconds > 0.0)
        {
            cut.power = Some(p.power as f32);
            cut.bend = Some(p.bend as f32);
        }
        cut
    }

    /// Whether it met material.
    pub fn in_material(&self) -> bool {
        self.contact == Contact::Material
    }

    /// How long it is in material, in seconds, where its chips are known.
    pub fn seconds_in_material(&self) -> f64 {
        self.by_state.iter().map(|s| f64::from(*s)).sum()
    }

    /// Where most of its time in material falls against the window: `None`
    /// where its chips are not known or it spent none.
    pub fn state(&self) -> Option<State> {
        self.chip?;
        STATES
            .into_iter()
            .zip(self.by_state)
            .filter(|(_, s)| *s > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(s, _)| s)
    }

    /// Whether the cut was ever full width.
    pub fn full_width(&self) -> bool {
        self.full_width_depth > 0.0
    }

    /// How wide the cut was, as a share of the bit's diameter, from the
    /// side's arc of engagement: a flat side cutting a share `w` of its
    /// diameter has `cos arc = 1 − 2w`, so `w = (1 − cos arc) / 2`, a half
    /// circle all of it. Nothing where the side met no material.
    pub fn width(&self) -> f64 {
        let arc = f64::from(self.arc).clamp(0.0, std::f64::consts::PI);
        (1.0 - arc.cos()) / 2.0
    }
}

/// What an operation's chips come to in all, without its moves', which are
/// each kept with its move ([`Cut`]).
#[derive(Debug, Clone, PartialEq)]
pub struct OpChips {
    /// The window its bit wants.
    pub window: Window,
    /// Whether the window's tool is taken to be carbide, the tool cutting a
    /// metal and not saying what it is made of.
    pub tool_assumed: bool,
    /// Whether the speeds are the machine's, as its motion says; else the
    /// feeds asked.
    pub machine: bool,
    /// How long it is in material with its chip below, inside and above the
    /// window, in seconds.
    pub seconds: ByState,
    /// How far it goes in material so, in millimetres.
    pub length: ByState,
    /// Its largest chip, and where.
    pub largest: Option<Place>,
    /// How long it is in material with its chip in each thousandth of a
    /// millimetre, thinnest first, in seconds ([`Chips::by_thickness`]).
    pub by_thickness: Vec<f64>,
}

impl OpChips {
    /// What `chips` come to in all.
    pub fn of(chips: &Chips) -> Self {
        Self {
            window: chips.window,
            tool_assumed: chips.tool_assumed,
            machine: chips.machine,
            seconds: chips.seconds,
            length: chips.length,
            largest: chips.largest,
            by_thickness: chips.by_thickness().to_vec(),
        }
    }
}

/// An operation's chips in all, or why it has none: `None` where the run did
/// not read what its tool met.
pub type Chipped = Option<Result<OpChips, Unknown>>;

/// What an operation asks of the spindle and the tool in all, in a metal
/// ([`camcraft_toolpath::load::power`]), without its moves', which are each kept
/// with its move ([`Cut`]).
#[derive(Debug, Clone, PartialEq)]
pub struct OpPower {
    /// Its spindle speed, in rev/min.
    pub rpm: f64,
    /// What the material's cutting force is taken as.
    pub law: Law,
    /// Its tool, as a beam.
    pub beam: Beam,
    /// The torque the machine's spindle has at its speed, in N·m, where the
    /// machine says its power.
    pub spindle: Option<f64>,
    /// Its power there, in kW, where the machine says it.
    pub spindle_kw: Option<f64>,
    /// How far its tool may bend at the tip, in millimetres: camcraft's
    /// limit for it ([`camcraft_toolpath::load::power::bend_limit`]).
    pub bend_limit: f64,
    /// The most power it asks, in kW, and where.
    pub most: Option<Place>,
    /// The power half its time worked out asks or less, in kW.
    pub typical: Option<f64>,
    /// The most its tool bends at the tip, in millimetres, and where.
    pub most_bend: Option<Place>,
    /// How long it is in material with its power worked out, in seconds.
    pub seconds: f64,
    /// How long it cuts with its end alone, where its power is not worked
    /// out, in seconds.
    pub unworked: f64,
    /// How long it asks more torque than the spindle has, in seconds.
    pub over_spindle: f64,
    /// How long it bends its tool past the limit, in seconds.
    pub over_bend: f64,
}

impl OpPower {
    /// What `power` comes to on `machine`'s spindle where it says its
    /// power, its tool held to `bend_limit` millimetres.
    pub fn of(power: &Power, machine: Option<&Machine>, bend_limit: f64) -> Self {
        let spindle_kw = machine.and_then(|m| m.power_at(power.rpm));
        Self {
            rpm: power.rpm,
            law: power.law,
            beam: power.beam,
            spindle: machine.and_then(|m| m.torque_at(power.rpm)),
            spindle_kw,
            bend_limit,
            most: power.most,
            typical: power.typical(),
            most_bend: power.most_bend,
            seconds: power.seconds,
            unworked: power.unworked,
            over_spindle: spindle_kw.map_or(0.0, |kw| power.seconds_over(kw)),
            over_bend: power.seconds_bent_over(bend_limit),
        }
    }

    /// The torque `kw` takes at its spindle speed, in N·m.
    pub fn torque(&self, kw: f64) -> f64 {
        camcraft_job::torque(kw, self.rpm)
    }

    /// The power the spindle has at its speed, in kW, where the machine says.
    pub fn spindle_power(&self) -> Option<f64> {
        self.spindle_kw
    }

    /// The share of the spindle's torque `kw` takes, 1 all of it, where the
    /// machine says its power.
    pub fn share(&self, kw: f64) -> Option<f64> {
        self.spindle
            .filter(|t| *t > 0.0)
            .map(|t| self.torque(kw) / t)
    }
}

/// An operation's power in all, or why it has none: `None` where the stock
/// is not a metal, the operation names no tool, or the run did not read what
/// its tool met.
pub type Powered = Option<Result<OpPower, Unknown>>;
