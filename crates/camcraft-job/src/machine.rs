//! A machine, as far as a job needs to know it: the post processor its
//! programs are written with ([decision 0081]), what its spindle holds a
//! tool in ([decision 0021]), and how it moves ([decision 0053]). On a router
//! that holds the bit in its own collet there is no holder: the collet nut and
//! the spindle's nose are what reach down past the tool, the same for every
//! tool, so the machine gives their shape, and a tool with no holder of its own
//! is checked with it. On a machine whose tools sit in holders (ISO20, ISO30,
//! BT30), each tool's holder is its own.
//!
//! How it moves is optional: given, a run says how long each operation takes
//! on this machine, speeding up and slowing down as it does, beside how long
//! it would take at the feeds asked (`camcraft_toolpath::path::motion`).
//!
//! So is what its spindle can do: the speeds it turns at, its power and the
//! speed from which it has all of it, whether it reverses, which coolant the
//! machine has, and whether it should rough conventional. Each figure given is
//! checked against the programs written for it; one left out is not checked.
//!
//! [decision 0021]: ../../../docs/decisions/0021-shank-and-holder.md
//! [decision 0053]: ../../../docs/decisions/0053-how-a-machine-moves.md
//! [decision 0081]: ../../../docs/decisions/0081-the-post-is-the-machines.md

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::entries::Range;
use super::limits::machine as limits;
use super::limits::program::TOOL_NUMBER;
use super::tool_numbers::by_number;
use super::{Coolant, HolderSegment, TableTool, is_default};

/// A machine a setup is cut on.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Machine {
    /// Which machine of the machine library, or of the built-in ones, this
    /// is, where it is one: the same there and in every job that took it, so
    /// the job's copy follows it in the app, as a tool's does
    /// ([`super::ToolSpec::id`]). It decides nothing that is cut or posted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// What it is, for the person: "Avid PRO4848, 80 mm ER20 spindle".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The post processor its programs are written with: its controller's. A
    /// built-in name, or a profile file: in a job, relative to the job file's
    /// folder; in the machine library, relative to the library file's; or
    /// absolute. Left out, [`DEFAULT_POST`].
    #[serde(default = "default_post", skip_serializing_if = "is_default_post")]
    pub post: String,
    /// What its spindle takes a tool in: "ER20", "ISO30". For the person, and
    /// for which holders suit it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub spindle: String,
    /// Whether its tools sit in holders of their own, changed with them, as
    /// an ATC spindle's do: then a tool's holder is checked, and the nose
    /// only above a tool that has none.
    #[serde(default, skip_serializing_if = "is_default")]
    pub holders: bool,
    /// The spindle's nose, from the face the tool comes out of upward, as a
    /// holder's segments are: its collet nut, then the spindle's own body.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nose: Vec<HolderSegment>,
    /// How it moves, where the job says: without it a run says nothing of
    /// how long a program takes on this machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<Motion>,
    /// The fastest feed a program may ask of it outside rapids, in mm/min,
    /// where it is less rigid than its top speeds: what adaptive clearing fed
    /// from the cut goes at through air, and its thin cuts no faster
    /// (decision 0070). Left out, the slower of its X and Y top speeds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fastest_feed: Option<f64>,
    /// The slowest its spindle turns, in rev/min, where it says: a program
    /// asking slower cannot run as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_rpm: Option<u32>,
    /// The fastest its spindle turns, in rev/min, where it says: a program
    /// asking faster cannot run as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_rpm: Option<u32>,
    /// Its spindle's power, in kW, from [`Machine::rated_rpm`] up: what its
    /// nameplate says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<f64>,
    /// The speed from which its spindle has all its power, in rev/min, the
    /// nameplate's rated speed: below it, its torque is what it is there,
    /// and its power falls with the speed; above it, its power is constant
    /// and its torque falls. Left out, its [`Machine::max_rpm`], as a
    /// router's spindle is rated at its top speed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_rpm: Option<u32>,
    /// Whether its spindle turns counter-clockwise too, where it says: one
    /// that cannot is asked in vain for a left-hand tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverses: Option<bool>,
    /// The coolant it has, of the kinds a tool asks for, where it says: none
    /// is an empty list. Off is always to be had.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coolant: Option<Vec<Coolant>>,
    /// Whether it should rough conventional, as a machine whose screws have
    /// play should: climbing pulls the table into the cutter by the play.
    #[serde(default, skip_serializing_if = "is_default")]
    pub rough_conventional: bool,
    /// Its tool table: the cutter it holds under each number, one a number,
    /// as its changer is loaded or its control lists them ([decision 0132]).
    /// The machine's own, set in the machine library and followed from there
    /// as the rest of it is; empty where the person keeps none, and then it
    /// is not in use. Read through [`super::Job::tool_numbers_on`]. It moves
    /// no cut.
    ///
    /// [decision 0132]: ../../../docs/decisions/0132-tool-numbers-are-the-machines.md
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        with = "by_number"
    )]
    pub tool_table: BTreeMap<u32, TableTool>,
    /// The number typed in this job for a tool of the job, by its name, over
    /// the tool table's. It numbers the job's tools, so it is the job's
    /// alone: following the machine library keeps it as the job has it, and
    /// no library machine has any. It moves no cut.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tool_numbers: BTreeMap<String, u32>,
    /// The number each tool of the job that is neither typed one nor in the
    /// tool table was given, by its name, kept so that it does not change
    /// ([`super::Job::keep_tool_numbers`]). The job's alone, as
    /// [`Machine::tool_numbers`] is, and apart from it, so that a tool loaded
    /// on the machine later takes the table's number. It moves no cut.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub given_numbers: BTreeMap<String, u32>,
}

/// The post processor a machine that does not say is written with.
pub const DEFAULT_POST: &str = "masso";

fn default_post() -> String {
    DEFAULT_POST.into()
}

fn is_default_post(post: &String) -> bool {
    post == DEFAULT_POST
}

impl Default for Machine {
    /// A machine that says nothing but that it posts with [`DEFAULT_POST`].
    fn default() -> Self {
        Self {
            id: None,
            description: String::new(),
            post: default_post(),
            spindle: String::new(),
            holders: false,
            nose: Vec::new(),
            motion: None,
            fastest_feed: None,
            min_rpm: None,
            max_rpm: None,
            power: None,
            rated_rpm: None,
            reverses: None,
            coolant: None,
            rough_conventional: false,
            tool_table: BTreeMap::new(),
            tool_numbers: BTreeMap::new(),
            given_numbers: BTreeMap::new(),
        }
    }
}

impl Machine {
    /// A machine that says nothing but its post, `post`: one a run reads as
    /// it read no machine at all, as a setup cut on none is, from before every program had
    /// one.
    pub fn posting(post: impl Into<String>) -> Self {
        Self {
            post: post.into(),
            ..Self::default()
        }
    }

    /// Whether it says nothing but its post, which library machine it is and
    /// the numbers it gives tools aside: nothing it holds a tool in, nothing of how it moves or of its
    /// spindle, nothing for the person. A run, its checks and its programs
    /// are what they are with no machine.
    pub fn says_only_its_post(&self) -> bool {
        self.as_cut() == Self::default()
    }

    /// It as it shapes a run: which library machine it is, its post and the
    /// numbers it gives tools, said as no machine's. None moves a cut; the
    /// post and the numbers shape only what is written of it.
    pub fn as_cut(&self) -> Self {
        Self {
            id: None,
            post: default_post(),
            tool_table: BTreeMap::new(),
            tool_numbers: BTreeMap::new(),
            given_numbers: BTreeMap::new(),
            ..self.clone()
        }
    }

    /// It as the paths a strategy makes for it read it
    /// ([`WorkStage::Paths`](super::WorkStage::Paths)): what holds a tool,
    /// and whether it says how it moves, how fast being only a feed's to read
    /// (decision 0130).
    pub fn as_shaping(&self) -> Self {
        Self {
            holders: self.holders,
            nose: self.nose.clone(),
            motion: self.motion.map(|_| Motion {
                top_speed: [0.0; 3],
                acceleration: [0.0; 3],
                junction_deviation: 0.0,
            }),
            ..Self::default()
        }
    }

    /// Whether it and `other` are one machine as a run reads them
    /// ([`Machine::as_cut`]): the same in everything but which library
    /// machine each is, its post and the numbers it gives tools. Asked
    /// without copying either, as the
    /// app asks it of each setup's machine on every frame.
    // Figures are held to be exactly the same, as the machines' own equality
    // holds them: a machine as it was typed, not a measurement.
    #[allow(clippy::float_cmp)]
    pub fn cuts_as(&self, other: &Self) -> bool {
        // Every field is named, so a new one is put here on one side or the
        // other, and in `as_cut` with it: a test holds the two to agree.
        let Self {
            id: _,
            description,
            post: _,
            spindle,
            holders,
            nose,
            motion,
            fastest_feed,
            min_rpm,
            max_rpm,
            power,
            rated_rpm,
            reverses,
            coolant,
            rough_conventional,
            tool_table: _,
            tool_numbers: _,
            given_numbers: _,
        } = self;
        *description == other.description
            && *spindle == other.spindle
            && *holders == other.holders
            && *nose == other.nose
            && *motion == other.motion
            && *fastest_feed == other.fastest_feed
            && *min_rpm == other.min_rpm
            && *max_rpm == other.max_rpm
            && *power == other.power
            && *rated_rpm == other.rated_rpm
            && *reverses == other.reverses
            && *coolant == other.coolant
            && *rough_conventional == other.rough_conventional
    }

    /// Whether it is `other` in everything but which library machine it is
    /// ([`Machine::id`]).
    pub fn same_but_id(&self, other: &Self) -> bool {
        if self.id == other.id {
            return self == other;
        }
        let mut mine = self.clone();
        mine.id.clone_from(&other.id);
        mine == *other
    }

    /// It, saying nothing of which library machine it is.
    pub fn without_id(&self) -> Self {
        Self {
            id: None,
            ..self.clone()
        }
    }

    /// What holds a tool without a holder of its own, where the machine says.
    pub fn nose(&self) -> Option<&[HolderSegment]> {
        (!self.nose.is_empty()).then_some(self.nose.as_slice())
    }

    /// The speed from which its spindle has all its power, in rev/min: its
    /// [`Machine::rated_rpm`], or else its [`Machine::max_rpm`].
    fn full_power_from(&self) -> Option<f64> {
        self.rated_rpm.or(self.max_rpm).map(f64::from)
    }

    /// The power its spindle has at `rpm`, in kW, where it says its power and
    /// a speed to rate it at: all of it from its rated speed up, and below,
    /// as much as a constant torque gives, falling with the speed to none at
    /// rest.
    pub fn power_at(&self, rpm: f64) -> Option<f64> {
        let power = self.power?;
        let rated = self.full_power_from()?;
        Some(power * (rpm.max(0.0) / rated).min(1.0))
    }

    /// The torque its spindle has at `rpm`, in N·m, where it says its power
    /// and a speed to rate it at: constant up to its rated speed, what its
    /// power gives there, and above it falling as its power is spread over
    /// more turns. `P [kW] · 30 000 / (π n)`.
    pub fn torque_at(&self, rpm: f64) -> Option<f64> {
        let power = self.power?;
        let rated = self.full_power_from()?;
        Some(torque(power, rpm.max(rated)))
    }

    /// Whether it has coolant `coolant`, where it says what it has: off is
    /// always had.
    pub fn has_coolant(&self, coolant: Coolant) -> Option<bool> {
        let had = self.coolant.as_ref()?;
        Some(coolant == Coolant::Off || had.contains(&coolant))
    }

    /// The first thing about it no machine can have, if there is one: what a
    /// job naming it refuses, and what a library of machines will not keep.
    pub fn fault(&self) -> Option<MachineFault> {
        if let Some(i) = self.nose.iter().position(|s| {
            [s.lower_diameter, s.upper_diameter, s.length]
                .iter()
                .any(|v| !limits::NOSE.holds(*v))
        }) {
            return Some(MachineFault::Nose(i + 1));
        }
        if self
            .fastest_feed
            .is_some_and(|f| !limits::FASTEST_FEED.holds(f))
        {
            return Some(MachineFault::FastestFeed);
        }
        if let Some(fault) = self.spindle_fault() {
            return Some(MachineFault::Spindle(fault));
        }
        if self
            .tool_table
            .keys()
            .any(|n| !TOOL_NUMBER.holds(f64::from(*n)))
        {
            return Some(MachineFault::ToolZero);
        }
        self.motion
            .as_ref()
            .and_then(Motion::fault)
            .map(MachineFault::Motion)
    }

    /// The first figure of its spindle's no spindle can have, if there is one.
    fn spindle_fault(&self) -> Option<SpindleFault> {
        let out = |range: Range, rpm: Option<u32>| rpm.is_some_and(|r| !range.holds(f64::from(r)));
        if out(limits::MOST_RPM, self.max_rpm) {
            return Some(SpindleFault::MaxRpm);
        }
        if let (Some(least), Some(most)) = (self.min_rpm, self.max_rpm)
            && least > most
        {
            return Some(SpindleFault::Range);
        }
        if self.power.is_some_and(|p| !limits::POWER.holds(p)) {
            return Some(SpindleFault::Power);
        }
        if out(limits::RATED_RPM, self.rated_rpm) {
            return Some(SpindleFault::RatedRpm);
        }
        if let (Some(rated), Some(most)) = (self.rated_rpm, self.max_rpm)
            && rated > most
        {
            return Some(SpindleFault::RatedAboveMost);
        }
        None
    }
}

/// Which of a [`Machine`]'s spindle figures is not one a spindle can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpindleFault {
    /// The fastest it turns is nought.
    MaxRpm,
    /// The slowest it turns is above the fastest.
    Range,
    /// Its power is not above zero, or not finite.
    Power,
    /// The speed from which it has all its power is nought.
    RatedRpm,
    /// The speed from which it has all its power is above the fastest it
    /// turns.
    RatedAboveMost,
}

impl std::fmt::Display for SpindleFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::MaxRpm => "its spindle's fastest speed must be above zero",
            Self::Range => "its spindle's slowest speed must not be above its fastest",
            Self::Power => "its spindle's power must be above zero",
            Self::RatedRpm => "the speed its spindle has all its power from must be above zero",
            Self::RatedAboveMost => {
                "the speed its spindle has all its power from must not be above its fastest"
            }
        })
    }
}

/// What about a [`Machine`] is not one a machine can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineFault {
    /// A segment of its nose, counted from one, has a diameter or a length
    /// that is not above zero, or not finite.
    Nose(usize),
    /// Its fastest feed is not above zero, or not finite.
    FastestFeed,
    /// A figure of its spindle.
    Spindle(SpindleFault),
    /// Its tool table has a tool under the number nought.
    ToolZero,
    /// A figure of how it moves.
    Motion(MotionFault),
}

impl std::fmt::Display for MachineFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Nose(segment) => write!(
                f,
                "nose segment {segment} needs positive diameters and a length"
            ),
            Self::FastestFeed => write!(f, "its fastest feed must be above zero"),
            Self::Spindle(fault) => fault.fmt(f),
            Self::ToolZero => write!(
                f,
                "its tool table has a tool as T0: tool numbers start at 1, T0 is no tool"
            ),
            Self::Motion(fault) => fault.fmt(f),
        }
    }
}

/// How a machine moves: what it does, not what its controller is set to.
///
/// Each figure is best fitted from a timed run of the machine, and may
/// differ from its controller's settings: a controller whose planner takes
/// corners more briskly than this model does fits a higher acceleration than
/// it is set to. Every figure is the machine's, in millimetres, whatever
/// units a program is posted in.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Motion {
    /// The fastest each axis goes, X, Y and Z, in mm/min: rapids go at it,
    /// and no feed goes faster.
    pub top_speed: [f64; 3],
    /// How quickly each axis speeds up and slows down, X, Y and Z, in mm/s².
    pub acceleration: [f64; 3],
    /// How far from a corner the machine may stray going round it without
    /// stopping, in millimetres: the junction deviation of GRBL's planner,
    /// which decides how fast a corner is taken.
    pub junction_deviation: f64,
}

/// Which of a [`Motion`]'s figures is not one a machine can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionFault {
    /// An axis's top speed is not above zero, or not finite.
    TopSpeed(usize),
    /// An axis's acceleration is not above zero, or not finite.
    Acceleration(usize),
    /// The junction deviation is below zero, or not finite.
    JunctionDeviation,
}

impl std::fmt::Display for MotionFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let axis = |i: &usize| ["X", "Y", "Z"].get(*i).copied().unwrap_or("?");
        match self {
            Self::TopSpeed(i) => write!(f, "its {} top speed must be above zero", axis(i)),
            Self::Acceleration(i) => write!(f, "its {} acceleration must be above zero", axis(i)),
            Self::JunctionDeviation => write!(f, "its junction deviation must not be below zero"),
        }
    }
}

impl Motion {
    /// The first figure a machine cannot have, if there is one.
    pub fn fault(&self) -> Option<MotionFault> {
        if let Some(i) = self
            .top_speed
            .iter()
            .position(|v| !limits::TOP_SPEED.holds(*v))
        {
            return Some(MotionFault::TopSpeed(i));
        }
        if let Some(i) = self
            .acceleration
            .iter()
            .position(|v| !limits::ACCELERATION.holds(*v))
        {
            return Some(MotionFault::Acceleration(i));
        }
        (!limits::JUNCTION_DEVIATION.holds(self.junction_deviation))
            .then_some(MotionFault::JunctionDeviation)
    }
}

/// The torque `power` kW takes at `rpm`, in N·m: `P · 30 000 / (π n)`.
/// Nothing at rest.
pub fn torque(power: f64, rpm: f64) -> f64 {
    if rpm <= 0.0 {
        return 0.0;
    }
    power * 30_000.0 / (std::f64::consts::PI * rpm)
}
