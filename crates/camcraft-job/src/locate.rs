//! How a setup that turns the block over is lined up on the machine
//! ([decision 0125]): by the block's edges, as every setup was before, or on
//! two dowel pins.
//!
//! With pins, the setup the block is turned from bores two holes through the
//! stock and into the spoilboard, on the line the block turns about. Turned
//! over about that line, the block's holes come down over the same holes in
//! the spoilboard, and two pins through both hold it where the first setup
//! had it. The holes are an operation of the first setup, which the job
//! keeps for the pins ([`Job::keep_pin_holes`]): its place in the order, its
//! name, its tool and feeds are stored like any operation's; where the holes
//! go, how wide and how deep, is worked out whenever the setup is laid out,
//! from the pins' settings, the stock and the models
//! ([`camcraft_core::setup::pins`]), so it never goes stale.
//!
//! [decision 0125]: ../../../docs/decisions/0125-locating-a-block-turned-over.md

use serde::{Deserialize, Serialize};

use super::{Job, JobError, MadeFor, Operation, StrategySpec, ToolKind, ToolSpec};
use crate::orientation::Orientation;

/// How a setup is lined up on the machine.
#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize, Serialize)]
#[serde(tag = "by", rename_all = "kebab-case")]
pub enum Locate {
    /// By the block's edges and top, found again with the block turned over:
    /// the work zero is where the setup's origin says, as for any setup.
    #[default]
    Edges,
    /// On two dowel pins, in holes the setup it starts from bores
    /// ([`Pins`]).
    Pins(Pins),
}

impl Locate {
    /// The pins, where it is located on them.
    pub fn pins(&self) -> Option<&Pins> {
        match self {
            Locate::Edges => None,
            Locate::Pins(p) => Some(p),
        }
    }
}

/// Two dowel pins a setup is located on: how thick they are, how much wider
/// their holes are, and how far the holes go into the spoilboard.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pins {
    /// The pins' diameter, in millimetres: one of [`PIN_SIZES`] as the app
    /// offers them, 6 mm unless set.
    #[serde(default = "default_pin")]
    pub pin: f64,
    /// How much wider than the pin each hole is bored, in millimetres, so the
    /// pin slides in by hand: [`FIT`] unless set.
    #[serde(default = "default_fit")]
    pub fit: f64,
    /// How far the holes go on into the spoilboard below the stock, in
    /// millimetres, for the pins to stand in: [`INTO_SPOILBOARD`] unless set.
    #[serde(default = "default_into")]
    pub into_spoilboard: f64,
}

impl Default for Pins {
    fn default() -> Self {
        Self {
            pin: default_pin(),
            fit: FIT,
            into_spoilboard: INTO_SPOILBOARD,
        }
    }
}

impl Pins {
    /// The holes' diameter: the pin's and the fit.
    pub fn hole(&self) -> f64 {
        self.pin + self.fit
    }

    /// What pins start at in a job in `unit`: in inches, a 1/4" pin, a fit of
    /// four thousandths and 1/4" into the spoilboard; otherwise the defaults.
    pub fn fresh(unit: super::LengthUnit) -> Self {
        match unit {
            super::LengthUnit::Mm => Self::default(),
            super::LengthUnit::Inch => Self {
                pin: 6.35,
                fit: 0.1016,
                into_spoilboard: 6.35,
            },
        }
    }
}

/// A common size of dowel pin, as the app offers it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinSize {
    /// How it is sold: "6 mm", "1/4 in".
    pub name: &'static str,
    /// Its diameter, in millimetres.
    pub diameter: f64,
}

/// The pin sizes the app offers: the common metric and inch dowel pins a
/// woodworker or a machinist keeps.
pub const PIN_SIZES: [PinSize; 6] = [
    PinSize {
        name: "6 mm",
        diameter: 6.0,
    },
    PinSize {
        name: "8 mm",
        diameter: 8.0,
    },
    PinSize {
        name: "10 mm",
        diameter: 10.0,
    },
    PinSize {
        name: "1/4 in",
        diameter: 6.35,
    },
    PinSize {
        name: "5/16 in",
        diameter: 7.9375,
    },
    PinSize {
        name: "3/8 in",
        diameter: 9.525,
    },
];

/// How much wider than its pin a hole is bored, in millimetres, unless set:
/// a tenth, so a pin slides in by hand and still holds the block to within
/// a tenth, where a hole the pin's own size would need it driven in.
pub const FIT: f64 = 0.1;

/// How far a hole goes on into the spoilboard, in millimetres, unless set:
/// a 6 mm pin stands in a diameter of it, and a hole through 19 mm (3/4 in)
/// stock and 6 mm on is 25 mm deep, within the flutes of the common 6 mm or
/// 1/4 in end mill.
pub const INTO_SPOILBOARD: f64 = 6.0;

fn default_pin() -> f64 {
    6.0
}

fn default_fit() -> f64 {
    FIT
}

fn default_into() -> f64 {
    INTO_SPOILBOARD
}

/// Which way a block turns over between two setups, as the earlier setup's
/// axes have it: end over end about a line along its X, or along its Y.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnAbout {
    /// About a line along X: Y and Z change sign.
    X,
    /// About a line along Y: X and Z change sign.
    Y,
}

impl TurnAbout {
    /// Which of the earlier setup's coordinates the line runs along: 0 for X,
    /// 1 for Y.
    pub fn along(self) -> usize {
        match self {
            TurnAbout::X => 0,
            TurnAbout::Y => 1,
        }
    }

    /// The coordinate across the line, which the turn changes the sign of.
    pub fn across(self) -> usize {
        1 - self.along()
    }
}

/// What a setup has to do with dowel pins, for what the operator is told
/// at the machine: the work zero card and the programs' headers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinRole {
    /// It bores the holes, through the block and into the spoilboard, that
    /// setup `located` is set on.
    Bores {
        /// The setup set on the pins, by name.
        located: String,
    },
    /// It is set on the pins in the holes setup `from` bores, and takes its
    /// X and Y zero from it.
    On {
        /// The setup that bores the holes, by name.
        from: String,
    },
}

/// How a block stood `earlier` is turned over to stand `later`, where that
/// is end over end about a line along the earlier setup's X or Y: its top
/// down and one of its sides along the same way. `None` for any other
/// turn: stood on a side, turned about Z, or turned about a diagonal.
pub fn turn_about(earlier: Orientation, later: Orientation) -> Option<TurnAbout> {
    if later.z != earlier.z.flipped() {
        return None;
    }
    if later.x == earlier.x {
        Some(TurnAbout::X)
    } else if later.x == earlier.x.flipped() {
        Some(TurnAbout::Y)
    } else {
        None
    }
}

/// Why a tool cannot bore a pin hole `hole` millimetres across, if it
/// cannot: it bores it down a helix inside the hole, so it must be a flat or
/// bull-nose end mill narrower than the hole and wider than half of it, or
/// a core would stand in the middle.
pub fn cannot_bore(tool: &ToolSpec, hole: f64) -> Option<String> {
    if !matches!(tool.kind, ToolKind::Flat | ToolKind::Bullnose) {
        return Some("a pin hole is bored down a helix with a flat or bull-nose end mill".into());
    }
    if tool.diameter > hole - 2.0 * HELIX_ROOM {
        return Some(format!(
            "the tool is {:.3} mm across, too wide to bore a {hole:.3} mm hole down a helix",
            tool.diameter
        ));
    }
    if tool.diameter <= hole / 2.0 {
        return Some(format!(
            "the tool is {:.3} mm across, no wider than half the {hole:.3} mm hole, so it \
             would leave a core standing in it",
            tool.diameter
        ));
    }
    None
}

/// The least room a pin hole leaves round its tool's centre, in millimetres:
/// what a bore's helix needs to be a helix
/// ([`camcraft_core::strategy::round`]'s least radius).
const HELIX_ROOM: f64 = 1.0e-3;

impl Job {
    /// Setup `index`'s pins, where it is located on them.
    pub fn pins_of(&self, index: usize) -> Option<&Pins> {
        self.setups.get(index)?.locate.pins()
    }

    /// The setup whose holes setup `index` is located on, by its place: the
    /// one it starts from, where it is located on pins.
    pub fn pinned_from(&self, index: usize) -> Option<usize> {
        let setup = self.setups.get(index)?;
        setup.locate.pins()?;
        let from = setup.starts_from.as_deref()?;
        self.setups.iter().position(|s| s.name == from)
    }

    /// The setup located on the pin holes setup `index` bores, by its place,
    /// and the operation that bores them: its first operation that bores pin
    /// holes for a setup of the job.
    pub fn pin_holes_of(&self, index: usize) -> Option<(usize, usize)> {
        let setup = self.setups.get(index)?;
        setup.operations.iter().enumerate().find_map(|(i, op)| {
            let located = op.locates.as_deref()?;
            let j = self.setups.iter().position(|s| s.name == located)?;
            Some((i, j))
        })
    }

    /// What setup `index` has to do with dowel pins ([`PinRole`]): it bores
    /// the holes another setup is set on, or is set on the pins itself.
    /// `None` for a setup that has nothing to do with pins.
    pub fn pin_role(&self, index: usize) -> Option<PinRole> {
        if let Some(from) = self.pinned_from(index) {
            let from = self.setups.get(from)?.name.clone();
            return Some(PinRole::On { from });
        }
        let (_, located) = self.pin_holes_of(index)?;
        let name = self.setups.get(located)?.name.clone();
        (self.pinned_from(located) == Some(index)).then_some(PinRole::Bores { located: name })
    }

    /// The work offsets setup `index`, set on pins, and the setup that
    /// bores their holes are cut at, as `(here, from)`: in NC program
    /// `output` where one is given, else in the first of the job's that
    /// writes both. `None` where no NC program writes both.
    pub fn pinned_offsets(&self, index: usize, output: Option<&str>) -> Option<(u8, u8)> {
        let here = &self.setups.get(index)?.name;
        let from = &self.setups.get(self.pinned_from(index)?)?.name;
        self.outputs_of(here)
            .filter(|o| output.is_none_or(|n| o.name == n))
            .find_map(|o| Some((o.setup(here)?.wcs, o.setup(from)?.wcs)))
    }

    /// How far beside a model the tools of setups `drilled` and `located`
    /// reach: the largest radius of any tool their operations name, but for
    /// the one that bores the holes; none where they name none. A pin hole
    /// is kept this much, its own radius and a margin clear of every model
    /// ([`camcraft_core::setup::pins`]), so the passes round a model in either setup
    /// come nowhere near a pin.
    pub fn pin_reach(&self, drilled: usize, located: usize) -> f64 {
        [drilled, located]
            .iter()
            .filter_map(|&i| self.setups.get(i))
            .flat_map(|s| &s.operations)
            .filter(|op| op.locates.is_none())
            .filter_map(|op| self.tool_for(op))
            .map(|t| t.diameter / 2.0)
            .fold(0.0, f64::max)
    }

    /// Check what setup `index` says of pins: located on them, it starts
    /// from a setup that starts from fresh blocks, holding the one layout at
    /// one place each, with one stock, turned end over end about X or Y, and
    /// that setup bores its holes; and each operation of it that bores pin
    /// holes bores them for a setup located on them that starts from it,
    /// with a tool that can.
    pub fn check_locate(&self, index: usize) -> Result<(), JobError> {
        let setup = self.setups.get(index).ok_or(JobError::NoSetups)?;
        if let Some(pins) = setup.locate.pins() {
            let refuse = |why: String| JobError::Pins {
                setup: setup.name.clone(),
                why,
            };
            limit_pins(&setup.name, pins)?;
            let Some(from) = setup.starts_from.as_deref() else {
                return Err(refuse(
                    "it starts from fresh stock, so there is nothing turned over to locate: \
                     start it from the setup that turns the block over, or locate it by the \
                     edges"
                        .into(),
                ));
            };
            let earlier = self.setups.iter().find(|s| s.name == from).ok_or_else(|| {
                JobError::UnknownStart {
                    setup: setup.name.clone(),
                    from: from.to_string(),
                }
            })?;
            if earlier.starts_from.is_some() {
                return Err(refuse(format!(
                    "'{from}', which bores the holes, starts from another setup's stock: pins \
                     locate a block turned over from fresh stock, its holes bored before it is \
                     turned"
                )));
            }
            let (Some(a), Some(b), 1, 1) = (
                earlier.places.first(),
                setup.places.first(),
                earlier.places.len(),
                setup.places.len(),
            ) else {
                return Err(refuse(
                    "pins locate one block at one place: it and the setup it starts from each \
                     hold their layout once"
                        .into(),
                ));
            };
            if self.layout(&b.layout).is_some_and(|l| l.stocks.len() != 1) {
                return Err(refuse(
                    "pins locate one block: its layout has more than one stock".into(),
                ));
            }
            if turn_about(a.orientation, b.orientation).is_none() {
                return Err(refuse(format!(
                    "it is not '{from}' turned end over end about X or Y: pins locate a block \
                     turned over about the line through them"
                )));
            }
            let bored = earlier
                .operations
                .iter()
                .any(|op| op.locates.as_deref() == Some(&setup.name));
            if !bored {
                return Err(refuse(format!(
                    "'{from}' has no operation boring its pin holes: set Locate by again in the \
                     app, which adds it, or add one with locates = \"{}\"",
                    setup.name
                )));
            }
        }
        for op in setup.operations.iter() {
            let Some(located) = op.locates.as_deref() else {
                continue;
            };
            let refuse = |why: String| JobError::PinHoles {
                op: format!("{}/{}", setup.name, op.name),
                why,
            };
            let Some(later) = self.setups.iter().find(|s| s.name == located) else {
                return Err(refuse(format!("the job has no setup '{located}'")));
            };
            let Some(pins) = later.locate.pins() else {
                return Err(refuse(format!(
                    "setup '{located}' is located by the edges, not on pins"
                )));
            };
            if later.starts_from.as_deref() != Some(&setup.name) {
                return Err(refuse(format!(
                    "setup '{located}' does not start from '{}'",
                    setup.name
                )));
            }
            if !matches!(op.strategy, StrategySpec::Bore { .. }) {
                return Err(refuse(
                    "pin holes are bored: its strategy must be bore".into(),
                ));
            }
            if !op.selection.is_empty() {
                return Err(refuse(
                    "its holes are where the pins go, so it picks nothing".into(),
                ));
            }
            // Pins no pin can be are said of the setup located on them.
            if limit_pins(&later.name, pins).is_err() {
                continue;
            }
            let hole = pins.hole();
            match self.tool_for(op) {
                None if op.tool.is_none() => {
                    return Err(refuse(format!(
                        "no tool of '{}' can bore the {hole:.3} mm holes: one is a flat end mill \
                         between {:.3} and {hole:.3} mm across. Add one, or choose another pin",
                        setup.name,
                        hole / 2.0
                    )));
                }
                // An unknown tool is said as any operation's is.
                None => {}
                Some(tool) => {
                    if let Some(why) = cannot_bore(tool, hole) {
                        return Err(refuse(why));
                    }
                }
            }
        }
        Ok(())
    }

    /// Keep every setup's pin holes as its pins ask: a setup located on pins
    /// has an operation boring them in the setup it starts from, first in
    /// its order, added where there is none; one boring them for a setup
    /// that is no longer located on pins, or no longer starts from its
    /// setup, or is no longer, is deleted, and taken out of the NC programs
    /// that list it. Each that is kept bores them with a tool that can
    /// ([`cannot_bore`]): its own, or else the widest that can of the tools
    /// its setup's other operations name, or none where none can, which the
    /// job's check then says ([`Job::check_locate`]). An NC program that
    /// lists the setup's operations lists one added. Whether anything
    /// changed.
    pub fn keep_pin_holes(&mut self) -> bool {
        let mut changed = false;
        // Those boring holes for no setup located on them from here.
        for i in 0..self.setups.len() {
            let Some(name) = self.setups.get(i).map(|s| s.name.clone()) else {
                continue;
            };
            let stale: Vec<String> = self.setups.get(i).map_or_else(Vec::new, |s| {
                s.operations
                    .iter()
                    .filter(|op| {
                        op.locates.as_deref().is_some_and(|l| {
                            !self.setups.iter().any(|t| {
                                t.name == l
                                    && t.locate.pins().is_some()
                                    && t.starts_from.as_deref() == Some(&name)
                            })
                        })
                    })
                    .map(|op| op.name.clone())
                    .collect()
            });
            for op in stale {
                if let Some(s) = self.setups.get_mut(i) {
                    s.operations.retain(|o| o.name != op);
                }
                self.remove_operation_refs(&name, &op);
                changed = true;
            }
        }
        // Each setup located on pins, with its holes where it starts from.
        for j in 0..self.setups.len() {
            let (Some(i), Some(pins), Some(located)) = (
                self.pinned_from(j),
                self.pins_of(j).copied(),
                self.setups.get(j).map(|s| s.name.clone()),
            ) else {
                continue;
            };
            let hole = pins.hole();
            let has = self
                .setups
                .get(i)
                .and_then(|s| {
                    s.operations
                        .iter()
                        .position(|o| o.locates.as_deref() == Some(&located))
                })
                .is_some();
            if !has {
                let op = self.fresh_pin_holes(i, &located, hole);
                let (setup, op_name) = match self.setups.get_mut(i) {
                    Some(s) => {
                        let name = op.name.clone();
                        s.operations.insert(0, op);
                        (s.name.clone(), name)
                    }
                    None => continue,
                };
                for entry in self.outputs.iter_mut().flat_map(|o| &mut o.setups) {
                    if entry.name == setup
                        && let Some(ops) = &mut entry.operations
                    {
                        ops.insert(0, op_name.clone());
                    }
                }
                changed = true;
                continue;
            }
            // Its tool, where it can no longer bore them.
            let fits = |job: &Job, op: &Operation| {
                job.tool_for(op)
                    .is_some_and(|t| cannot_bore(t, hole).is_none())
            };
            let kept_fits = self.setups.get(i).is_some_and(|s| {
                s.operations
                    .iter()
                    .filter(|o| o.locates.as_deref() == Some(&located))
                    .all(|o| fits(self, o))
            });
            if kept_fits {
                continue;
            }
            let tool = self.pin_tool(i, hole);
            if let Some(s) = self.setups.get_mut(i) {
                for op in s
                    .operations
                    .iter_mut()
                    .filter(|o| o.locates.as_deref() == Some(&located))
                {
                    if op.tool != tool && tool.is_some() {
                        op.tool.clone_from(&tool);
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    /// The widest tool that can bore a pin hole `hole` millimetres across
    /// ([`cannot_bore`]) of those setup `index`'s operations name, but for
    /// those boring pin holes, by name; the first of them in the setup's
    /// order where two are as wide. `None` where none can.
    pub fn pin_tool(&self, index: usize, hole: f64) -> Option<String> {
        let setup = self.setups.get(index)?;
        let mut best: Option<(&str, f64)> = None;
        for op in setup.operations.iter().filter(|o| o.locates.is_none()) {
            let (Some(name), Some(spec)) = (op.tool.as_deref(), self.tool_for(op)) else {
                continue;
            };
            if cannot_bore(spec, hole).is_some() {
                continue;
            }
            if best.is_none_or(|(_, d)| spec.diameter > d) {
                best = Some((name, spec.diameter));
            }
        }
        best.map(|(n, _)| n.to_string())
    }

    /// A new operation of setup `index` boring the pin holes, `hole`
    /// millimetres across, that setup `located` is located on: a bore down
    /// a helix 1 mm a turn (a twenty-fifth of an inch in inches), without
    /// leads, with the
    /// widest tool of the setup that can bore them ([`Job::pin_tool`]) and
    /// the feed and speed the setup's first operation with that tool cuts
    /// at, named "Pin holes" or, where that is taken, the first number after
    /// it that is not.
    fn fresh_pin_holes(&self, index: usize, located: &str, hole: f64) -> Operation {
        let tool = self.pin_tool(index, hole);
        let spec = tool.as_deref().and_then(|t| self.tools.get(t));
        let made_for = MadeFor::of(self, index);
        let pitch = match self.unit {
            super::LengthUnit::Mm => 1.0,
            super::LengthUnit::Inch => 1.016,
        };
        let strategy = StrategySpec::Bore {
            use_ramp_angle: false,
            ramp_angle: 2.0,
            pitch,
            multiple_passes: false,
            stepovers: 2,
            conventional: false,
            repeat: false,
            lead_to_center: false,
        };
        let taken: Vec<&str> = self
            .setups
            .get(index)
            .map(|s| s.operations.iter().map(|o| o.name.as_str()).collect())
            .unwrap_or_default();
        let name = std::iter::once("Pin holes".to_string())
            .chain((2..).map(|n| format!("Pin holes {n}")))
            .find(|n| !taken.contains(&n.as_str()))
            .unwrap_or_default();
        let mut op = Operation::fresh_for(name, strategy, (tool.clone(), spec, None), made_for);
        op.locates = Some(located.to_string());
        // Straight down into the hole and straight up out of it: a lead's
        // arc goes out beside the tool by its radius, and a pin hole leaves
        // the tool a few hundredths round it, so a lead would cut its wall
        // wider all the way up as the tool lifts out.
        op.linking.leads = None;
        op.expressions
            .retain(|setting, _| !setting.starts_with("linking.leads."));
        // As the setup already cuts with the tool.
        if let Some(donor) = self.setups.get(index).and_then(|s| {
            s.operations
                .iter()
                .find(|o| o.locates.is_none() && o.tool == tool && tool.is_some())
        }) {
            op.passes.feed = donor.passes.feed;
            op.passes.rpm = donor.passes.rpm;
            op.preset.clone_from(&donor.preset);
        }
        op
    }
}

/// Check the pins setup `setup` is located on are within what a pin can
/// be.
fn limit_pins(setup: &str, pins: &Pins) -> Result<(), JobError> {
    use super::limits::setup::{FIT, INTO_SPOILBOARD, PIN};
    let field = |k: &str| format!("setup '{setup}' locate.{k}");
    PIN.check(field("pin"), pins.pin)?;
    FIT.check(field("fit"), pins.fit)?;
    INTO_SPOILBOARD.check(field("into_spoilboard"), pins.into_spoilboard)
}
