//! An operation: its strategy, then what it machines (its geometry: a
//! selection, a 3D boundary or a 2D outline, and the faces it machines and
//! avoids), Heights, Passes and Linking.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    Boundary, Compensation, Depths, Entry, Heights, Job, Linking, MachiningBoundary, Outline,
    Passes, Preset, ProfileSide, Selection, StandIn, StockToLeave, StrategySpec, SurfaceAction,
    Surfaces, ToolKind, ToolSpec, is_default, is_yes, yes,
};
use super::{LengthUnit, starting};
use crate::metal::Metal;

/// What a new operation's roughing leaves on the part each way, in
/// millimetres, in a metal ([`Operation::fit_metal`]): a finishing pass in
/// metal takes a few tenths ([decision 0083]).
///
/// [decision 0083]: ../../../docs/decisions/0083-metals.md
pub const METAL_STOCK_TO_LEAVE: f64 = 0.2;

/// What a new operation is made for beyond its tool: the metal its setup's
/// stock is, whether the machine it is first written for roughs
/// conventional, and the job's unit ([`Operation::fresh_for`]). Made for
/// nothing, it starts as in wood, in millimetres.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MadeFor {
    /// The metal its setup's stock is, where it is one.
    pub metal: Option<&'static Metal>,
    /// Whether the machine roughs conventional ([`Machine::rough_conventional`](super::Machine::rough_conventional)).
    pub rough_conventional: bool,
    /// The job's unit: in inches, its lengths and feeds start at round inch
    /// values ([`Operation::fit_unit`]).
    pub unit: LengthUnit,
}

impl MadeFor {
    /// What a new operation in setup `index` of `job` is made for: the
    /// metal of the setup's first stock, where it is one, and the
    /// first machine that cuts the setup
    /// ([`Job::first_machine`]).
    pub fn of(job: &Job, index: usize) -> Self {
        let metal = job.setups.get(index).and_then(|s| job.metal_of(s));
        let rough_conventional = job
            .first_machine(index)
            .and_then(|m| job.spec(m))
            .is_some_and(|m| m.rough_conventional);
        Self {
            metal,
            rough_conventional,
            unit: job.unit,
        }
    }
}

/// One operation.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Operation {
    /// Name, for comments and diagnostics.
    pub name: String,
    /// Which strategy, and its own parameters.
    #[serde(flatten)]
    pub strategy: StrategySpec,
    /// Which cutter, by name from the job's tools. A new operation has none yet,
    /// and cannot run until it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// The tool's preset its values were copied from, by name. Only a record: the
    /// operation cuts with its own values, whatever the preset now says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// Faces and edges picked on the models, for whatever of it reads them: a
    /// boundary or outline of the selection, a height measured from it, the holes
    /// a drill drills.
    #[serde(default, skip_serializing_if = "is_default")]
    pub selection: Selection,
    /// The faces a 3D operation machines and those it keeps clear of
    /// ([`Uses::surfaces`](super::Uses::surfaces)).
    #[serde(default, skip_serializing_if = "is_default")]
    pub surfaces: Surfaces,
    /// Where a 3D operation's tool may go
    /// ([`Uses::boundary`](super::Uses::boundary)).
    #[serde(default, skip_serializing_if = "is_default")]
    pub boundary: MachiningBoundary,
    /// What a 2D operation cuts round or clears
    /// ([`Uses::outline`](super::Uses::outline)).
    #[serde(default, skip_serializing_if = "is_default")]
    pub outline: Outline,
    /// Where the tool travels, and the levels it cuts between.
    #[serde(default, skip_serializing_if = "is_default")]
    pub heights: Heights,
    /// How the passes are laid out.
    #[serde(default, skip_serializing_if = "is_default")]
    pub passes: Passes,
    /// How the tool moves between cuts.
    #[serde(default, skip_serializing_if = "is_default")]
    pub linking: Linking,
    /// Whether it runs. One turned off stays in the job, but is not worked out,
    /// cut, checked or posted.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub enabled: bool,
    /// The setup, by name, located on the dowel pins whose holes this
    /// operation bores ([decision 0125]): set only on the operation its
    /// setup's Locate by keeps ([`Job::keep_pin_holes`]), whose holes are
    /// where the pins go and are worked out from them, not picked. Unset,
    /// the default, for every other operation.
    ///
    /// [decision 0125]: ../../../docs/decisions/0125-locating-a-block-turned-over.md
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locates: Option<String>,
    /// Settings worked out from expressions, each by its place in the job file
    /// (`passes.stepover = "tool_diameter * 0.4"`): worked out again whenever
    /// what they read changes ([`Job::work_out_expressions`](super::Job::work_out_expressions)).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub expressions: BTreeMap<String, String>,
}

impl Operation {
    /// Take surface group `k` out of it, with its settings' formulas.
    pub fn remove_surface_group(&mut self, k: usize) {
        if k < self.surfaces.groups.len() {
            self.surfaces.groups.remove(k);
            crate::expressions::taken_out(&mut self.expressions, "surfaces.group", k);
        }
    }

    /// A new operation called `name` of `strategy`, with no tool yet, and
    /// everything else as a new one starts: the strategy's own multiple depths
    /// and stock to leave ([`StrategySpec::default_stepdown`],
    /// [`StrategySpec::default_stock_to_leave`]), its stepover and stepdown
    /// worked out from its tool once it has one
    /// ([`StrategySpec::default_expressions`]), and the rest as a job file that
    /// gives none has it.
    pub fn new(name: impl Into<String>, strategy: StrategySpec) -> Self {
        Self::new_in(name, strategy, StandIn::WOOD)
    }

    /// The same, its depths where no preset says them the material's,
    /// `stand_in` ([`StandIn`]).
    pub fn new_in(name: impl Into<String>, strategy: StrategySpec, stand_in: StandIn) -> Self {
        let strategy = strategy.fresh();
        let stepdown = strategy.default_stepdown();
        Self {
            name: name.into(),
            strategy,
            tool: None,
            preset: None,
            selection: Selection::default(),
            surfaces: Surfaces::default(),
            boundary: MachiningBoundary::default(),
            outline: Outline::default(),
            heights: Heights::fresh(),
            passes: Passes {
                stepdown,
                stock_to_leave: strategy.default_stock_to_leave(),
                ..Passes::default()
            },
            linking: Linking {
                entry: strategy.fresh_entry(),
                retraction: strategy.fresh_retraction(),
                ..Linking::default()
            },
            enabled: true,
            locates: None,
            // The stepdown's expression comes with the levels: with none, it
            // would put them back.
            expressions: strategy
                .default_expressions(stand_in)
                .into_iter()
                .filter(|(setting, _)| *setting != "passes.stepdown" || stepdown.is_some())
                .map(|(setting, text)| (setting.to_string(), text))
                .collect(),
        }
    }

    /// Why this operation cannot cut with `tool`, if it cannot.
    ///
    /// A cone slices badly into Z levels (its reach widens all the way up, so the
    /// levels need far too many offsets) and leaves no stock, nor any on a group
    /// of faces machined; it finishes, engraves and chamfers, and keeps clear of
    /// faces avoided, grown by their clearance as the pieces it then is
    /// (`camcraft_toolpath::cutter::allowance::Grown`).
    ///
    /// Negative stock shrinks the tool, so it can take no more than the tool's
    /// radius beside; and in 3D, where a round end has to stay round, no more
    /// than its corner radius down.
    pub fn cannot_use(&self, tool: &ToolSpec) -> Option<&'static str> {
        let uses = self.strategy.uses();
        // A thread mill's one tooth cuts a thread's profile and nothing else,
        // and nothing else cuts one.
        let threading = matches!(self.strategy, StrategySpec::Thread { .. });
        if tool.kind == ToolKind::ThreadMill && !threading {
            return Some("a thread mill only mills threads; use a thread operation");
        }
        if threading && tool.kind != ToolKind::ThreadMill {
            return Some(
                "a thread is milled with a thread mill, whose tooth cuts the thread's profile",
            );
        }
        let drilling = matches!(self.strategy, StrategySpec::Drill { .. });
        if tool.kind == ToolKind::Drill && !drilling {
            return Some("a drill only drills; use a drilling operation");
        }
        if drilling && !matches!(tool.kind, ToolKind::Drill | ToolKind::Flat) {
            return Some("drill holes with a drill, or a flat end mill that plunges");
        }
        if let StrategySpec::Drill {
            spot: Some(spot), ..
        } = self.strategy
        {
            if tool.kind != ToolKind::Drill {
                return Some("a spot is made by a drill's point: use a spot drill, or a drill");
            }
            if spot > tool.diameter {
                return Some("the spot is wider than the tool: its point is no wider than it is");
            }
        }
        if matches!(self.strategy, StrategySpec::Face { .. }) && tool.kind == ToolKind::Ball {
            return Some("a ball end mill cannot face flat; use a flat or bull-nose end mill");
        }
        if uses.stepover && self.passes.stepover > tool.diameter {
            return Some(
                "the stepover is wider than the tool: it would leave ridges between passes",
            );
        }
        let leave = self.stock_to_leave();
        let leaves = leave.radial != 0.0 || leave.axial != 0.0;
        let least = self.least_stock_to_leave(tool);
        if leave.radial <= least.radial {
            return Some("negative stock to leave beside must be less than the tool's radius");
        }
        if leave.axial < least.axial {
            return Some(
                "negative stock to leave down must be no more than the tool's corner radius",
            );
        }
        let chamfering = matches!(self.strategy, StrategySpec::Chamfer2d { .. });
        if chamfering && tool.kind != ToolKind::Cone {
            return Some(
                "a 2D chamfer cuts with a cone: use a chamfer mill or V-bit, whose flank \
                 makes the chamfer",
            );
        }
        let engraving = matches!(self.strategy, StrategySpec::Engrave { .. });
        if engraving && tool.kind != ToolKind::Cone {
            return Some(
                "an engraving cuts with a cone: use a V-bit or chamfer mill, whose flank \
                 touches the outline",
            );
        }
        if tool.kind != ToolKind::Cone {
            return None;
        }
        match self.strategy {
            StrategySpec::PocketClearing { .. }
            | StrategySpec::Adaptive { .. }
            | StrategySpec::Adaptive2d { .. } => {
                return Some(
                    "a V-bit or chamfer mill cannot rough in Z levels; use a parallel pass",
                );
            }
            StrategySpec::Contour { .. } | StrategySpec::Ramp { .. } => {
                return Some(
                    "a V-bit or chamfer mill cannot finish in Z levels; use a parallel pass",
                );
            }
            StrategySpec::Pencil { overthickness, .. } if overthickness != 0.0 => {
                return Some(
                    "a V-bit or chamfer mill has no overthickness: a cone grown all round is no \
                     longer a cone",
                );
            }
            StrategySpec::Flat { .. } => {
                return Some("a V-bit or chamfer mill cannot finish a flat");
            }
            StrategySpec::Pocket { .. } => {
                return Some("a V-bit or chamfer mill cannot clear a pocket's floor flat");
            }
            StrategySpec::Face { .. } => {
                return Some("a V-bit or chamfer mill cannot face flat");
            }
            StrategySpec::Bore { .. } | StrategySpec::Circular { .. } => {
                return Some(
                    "a V-bit or chamfer mill cannot cut a round wall straight: its width \
                     changes with depth",
                );
            }
            StrategySpec::Profile { side, .. } if side != ProfileSide::On => {
                return Some(
                    "a V-bit or chamfer mill profiles only on the line: its width changes \
                     with depth",
                );
            }
            StrategySpec::Slot { .. } => {
                return Some(
                    "a V-bit or chamfer mill cannot cut a slot's walls straight: its width \
                     changes with depth",
                );
            }
            StrategySpec::Trace { compensation, .. } if compensation != Compensation::Center => {
                return Some(
                    "a V-bit or chamfer mill traces only on the curve: its width changes \
                     with depth, so it has no one radius to keep beside it",
                );
            }
            StrategySpec::Chamfer2d {
                width, tip_offset, ..
            } if chamfer_reach(tool, width, tip_offset) > tool.diameter / 2.0 + 1e-9 => {
                return Some(
                    "the chamfer is wider than the tool's flank reaches: use a wider tool, \
                     or a smaller chamfer width or tip offset",
                );
            }
            StrategySpec::Engrave {
                depth: Some(depth), ..
            } if engrave_flank(tool).is_some_and(|most| depth > most + 1e-9) => {
                return Some(
                    "the engraving is deeper than the tool's flank reaches: use a wider \
                     tool, or a smaller depth",
                );
            }
            _ => {}
        }
        if leaves {
            return Some("a V-bit or chamfer mill cuts to size: set stock to leave to zero");
        }
        // A face avoided is kept its clearance from by the cone grown, its
        // pieces each dropped exactly; a face machined is cut to size.
        let group_leaves = self
            .surfaces
            .groups
            .iter()
            .any(|g| g.action == SurfaceAction::Machine && (g.radial != 0.0 || g.axial != 0.0));
        if uses.surfaces && group_leaves {
            return Some(
                "a V-bit or chamfer mill cuts faces machined to size: set each machined \
                 group's stock to leave to zero",
            );
        }
        None
    }

    /// Whether a drilling goes past the far face of a hole through the part
    /// by its `break_through`: one that only spots drills no hole through,
    /// and one given a Bottom goes down to that, or to a hole's own bottom
    /// rim where that is picked.
    pub fn breaks_through(&self) -> bool {
        matches!(self.strategy, StrategySpec::Drill { spot: None, .. })
            && self.heights.bottom.is_none()
    }

    /// A new operation called `name` of `strategy`, cutting with the job's tool
    /// `tool`, described by `spec`, and its preset `preset`: as
    /// [`Operation::new`] starts one, with the preset's values, on the part's
    /// silhouette as its strategy starts
    /// ([`StrategySpec::starting_containment`]), and with room round the part
    /// for the tool ([`Operation::fit_channel`]).
    pub fn fresh(
        name: impl Into<String>,
        strategy: StrategySpec,
        tool: (Option<String>, Option<&ToolSpec>, Option<&Preset>),
    ) -> Self {
        Self::fresh_for(name, strategy, tool, MadeFor::default())
    }

    /// The same, made for what `made_for` says: in a metal, fitted to it
    /// ([`Operation::fit_metal`]), and in a job in inches, its lengths and
    /// feeds made round inch values ([`Operation::fit_unit`]), before the
    /// preset's values are copied in, so that a preset's own values still
    /// win.
    pub fn fresh_for(
        name: impl Into<String>,
        strategy: StrategySpec,
        (tool, spec, preset): (Option<String>, Option<&ToolSpec>, Option<&Preset>),
        made_for: MadeFor,
    ) -> Self {
        let mut op = Self {
            tool,
            ..Self::new_in(name, strategy, StandIn::of(made_for.metal))
        };
        if let Some(metal) = made_for.metal {
            op.fit_metal(metal, made_for.rough_conventional);
        }
        op.fit_unit(made_for.unit);
        if let Some(p) = preset {
            op.apply_preset(p);
        }
        if let Some(containment) = strategy.starting_containment() {
            op.boundary.kind = Boundary::Silhouette;
            op.boundary.containment = containment;
        }
        op.fit_channel(spec);
        op
    }

    /// What a new operation starts with in `metal` ([decision 0083]),
    /// written into it so that the file says it, whatever its stock: into
    /// material down a helix where its strategy offers one, else along a
    /// ramp where it offers that, at no steeper than the metal's ramp
    /// angle; roughing, [`METAL_STOCK_TO_LEAVE`] left each way; on a
    /// machine that roughs conventional (`rough_conventional`), what it
    /// clears cut conventional ([`StrategySpec::cut_conventional`]); and
    /// drilling's pecks chosen by each hole's depth. Tabs are off in every
    /// new operation already.
    ///
    /// [decision 0083]: ../../../docs/decisions/0083-metals.md
    pub fn fit_metal(&mut self, metal: &Metal, rough_conventional: bool) {
        let uses = self.strategy.uses();
        self.linking.entry = [Entry::Helix, Entry::Ramp]
            .into_iter()
            .find(|e| uses.entries.contains(e))
            .or(self.linking.entry);
        self.linking.ramp_angle = self.linking.ramp_angle.min(metal.ramp);
        let leave = &mut self.passes.stock_to_leave;
        if leave.radial > 0.0 || leave.axial > 0.0 {
            *leave = StockToLeave {
                radial: METAL_STOCK_TO_LEAVE,
                axial: METAL_STOCK_TO_LEAVE,
            };
        }
        if rough_conventional && uses.clears {
            self.strategy.cut_conventional();
        }
        // A metal's chips are cleared as each hole's depth needs.
        if let StrategySpec::Drill { peck_by_depth, .. } = &mut self.strategy {
            *peck_by_depth = true;
        }
    }

    /// What a new operation starts with in a job in `unit`: in inches, each
    /// length and feed still at its millimetre start made the round inch
    /// value near it ([`starting`]); in millimetres, nothing changes. A
    /// value worked out by a formula is worked out again over it.
    pub fn fit_unit(&mut self, unit: LengthUnit) {
        if unit == LengthUnit::Mm {
            return;
        }
        let fit = |s: starting::Start, v: &mut f64| s.fit(v, unit);
        fit(
            starting::CLEARANCE_HEIGHT,
            &mut self.heights.clearance.offset,
        );
        fit(starting::RETRACT_HEIGHT, &mut self.heights.retract.offset);
        let passes = &mut self.passes;
        fit(starting::STEPOVER, &mut passes.stepover);
        if let Some(stepdown) = &mut passes.stepdown {
            fit(starting::FINE_LEVELS, stepdown);
            fit(starting::LEVELS, stepdown);
        }
        fit(starting::FEED, &mut passes.feed);
        fit(starting::MAX_CUT_STEP, &mut passes.max_cut_step);
        for leave in [
            &mut passes.stock_to_leave.radial,
            &mut passes.stock_to_leave.axial,
        ] {
            fit(starting::STOCK_TO_LEAVE, leave);
            fit(starting::METAL_STOCK_TO_LEAVE, leave);
        }
        fit(
            starting::SHANK_CLEARANCE,
            &mut passes.holder.shank_clearance,
        );
        fit(
            starting::HOLDER_CLEARANCE,
            &mut passes.holder.holder_clearance,
        );
        let linking = &mut self.linking;
        fit(starting::PLUNGE_FEED, &mut linking.plunge_feed);
        fit(starting::RETRACT_FEED, &mut linking.retract_feed);
        fit(starting::SAFE_DISTANCE, &mut linking.safe_distance);
        match &mut self.strategy {
            StrategySpec::Adaptive {
                lift_height,
                min_shallow_stepdown,
                max_shallow_stepover,
                ..
            } => {
                fit(starting::LIFT_HEIGHT, lift_height);
                fit(starting::MIN_SHALLOW_STEPDOWN, min_shallow_stepdown);
                fit(starting::MAX_SHALLOW_STEPOVER, max_shallow_stepover);
            }
            StrategySpec::Adaptive2d { lift_height, .. } => {
                fit(starting::LIFT_HEIGHT, lift_height);
            }
            StrategySpec::PocketClearing {
                min_ring_length, ..
            } => fit(starting::MIN_RING_LENGTH, min_ring_length),
            StrategySpec::Drill {
                break_through: Some(past),
                ..
            } => fit(starting::BREAK_THROUGH, past),
            StrategySpec::Bore { pitch, .. } => fit(starting::BORE_PITCH, pitch),
            StrategySpec::Thread { pitch, .. } => fit(starting::THREAD_PITCH, pitch),
            StrategySpec::Slot {
                ramp_clearance_height,
                ..
            } => fit(starting::SLOT_RAMP_CLEARANCE, ramp_clearance_height),
            StrategySpec::Chamfer2d { tip_offset, .. } => {
                fit(starting::CHAMFER_TIP_OFFSET, tip_offset);
            }
            _ => {}
        }
    }

    /// Room for `tool` round the part, as the Geometry tab gives it: a 3D
    /// boundary that [`MachiningBoundary::needs_room`] is offset by the tool's
    /// diameter, a channel two tools wide. Set once, as a number, so changing
    /// the tool later does not move it.
    pub fn fit_channel(&mut self, tool: Option<&ToolSpec>) {
        if self.strategy.uses().boundary
            && self.boundary.needs_room()
            && let Some(t) = tool
        {
            self.boundary.margin = t.diameter;
        }
    }

    /// Copy the values `preset` has into this operation, leaving the rest, and
    /// record where they came from.
    pub fn apply_preset(&mut self, preset: &Preset) {
        // What the preset gives is the setting's, not worked out over it.
        let mut given = |setting: &str| {
            self.expressions.remove(setting);
        };
        for (setting, is) in [
            ("passes.rpm", preset.rpm.is_some()),
            ("passes.feed", preset.feed.is_some()),
            ("linking.plunge_feed", preset.plunge_feed.is_some()),
            ("linking.ramp_feed", preset.ramp_feed.is_some()),
            ("linking.ramp_angle", preset.ramp_angle.is_some()),
            (
                "passes.stepdown",
                preset.stepdown.is_some() && !self.strategy.uses().load,
            ),
            (
                "linking.ramp_stepdown",
                preset.stepdown.is_some() && self.strategy.uses().load,
            ),
            (
                "passes.stock_to_leave.radial",
                preset.stock_to_leave.is_some(),
            ),
            (
                "passes.stock_to_leave.axial",
                preset.stock_to_leave.is_some(),
            ),
            (
                "passes.stepover",
                preset.stepover.is_some() && !self.strategy.uses().load,
            ),
        ] {
            if is {
                given(setting);
            }
        }
        if let Some(rpm) = preset.rpm {
            self.passes.rpm = Some(rpm);
        }
        if let Some(feed) = preset.feed {
            self.passes.feed = feed;
        }
        if let Some(plunge) = preset.plunge_feed {
            self.linking.plunge_feed = plunge;
        }
        if let Some(ramp) = preset.ramp_feed {
            self.linking.ramp_feed = Some(ramp);
        }
        if let Some(angle) = preset.ramp_angle {
            self.linking.ramp_angle = angle;
        }
        // A preset's stepover is a slotting or finishing one: an adaptive
        // operation's is its load, a fraction of it.
        if let Some(stepover) = preset.stepover
            && !self.strategy.uses().load
        {
            self.passes.stepover = stepover;
        }
        // A preset's stepdown is how deep its bit may cut full width in its
        // material. A strategy that holds the tool's load cuts as deep as the
        // flutes allow, and narrow: what the preset says is the depth a lap
        // of its slots and helixes, which are full width, takes; and, for 3D
        // adaptive, the cross-section its passes take, their load by its
        // stepdown, and how far apart its levels come back up over a slope
        // ([decision 0064]).
        if let Some(d) = preset.stepdown
            && self.strategy.uses().load
        {
            self.linking.ramp_stepdown = Some(d);
            if matches!(self.strategy, StrategySpec::Adaptive { .. }) {
                let [load, fine] = full_width(d);
                self.expressions.insert("passes.stepover".into(), load);
                self.expressions.insert("passes.fine_stepdown".into(), fine);
            }
        } else if let Some(d) = preset.stepdown {
            // Multiple depths stay as they were chosen, on or off.
            let depths = self.strategy.uses().depths;
            match (&mut self.strategy, depths) {
                (StrategySpec::Drill { peck, .. }, _) => *peck = Some(d),
                (_, Depths::Required) => self.passes.stepdown = Some(d),
                (_, Depths::Optional) if self.passes.stepdown.is_some() => {
                    self.passes.stepdown = Some(d)
                }
                _ => {}
            }
        }
        if let Some(s) = preset.stock_to_leave {
            self.passes.stock_to_leave = s;
        }
        self.preset = Some(preset.name.clone());
    }
}

/// The expressions for 3D adaptive clearing's load and fine stepdown where a
/// full-width cut may go `depth` millimetres deep ([decision 0064]): the
/// width at which a cut its stepdown deep takes the same cross-section,
/// `tool_diameter * depth / maximumStepdown`, no more than adaptive's own 0.4
/// of the tool; and levels over a slope no further apart than `depth`, and
/// no more than half its stepdown, so that there is room for them.
///
/// [decision 0064]: ../../../docs/decisions/0064-how-deep-and-how-wide-adaptive-cuts.md
pub fn full_width(depth: f64) -> [String; 2] {
    let depth = millimetres(depth);
    [
        format!("Math.min(tool_diameter * {depth} / maximumStepdown; tool_diameter * 0.4)"),
        format!("Math.min({depth}; maximumStepdown / 2)"),
    ]
}

/// `mm` as an expression writes a length: to a tenth of a micron, its unit
/// said.
fn millimetres(mm: f64) -> String {
    let text = format!("{mm:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    format!("{text}mm")
}

/// How deep `tool`'s flank reaches, from its tip to where it is its full
/// width: what an engraving with it may go down to at most. `None` for a tool
/// with no angle.
pub fn engrave_flank(tool: &ToolSpec) -> Option<f64> {
    let half = tool.angle?.to_radians() / 2.0;
    (half > 0.0 && half < std::f64::consts::FRAC_PI_2)
        .then(|| (tool.diameter - tool.tip_diameter) / 2.0 / half.tan())
}

/// How far out from a 2D chamfer's tool's axis the top of a chamfer `width`
/// across reaches, its tip `tip_offset` below the chamfer, with `tool`'s cone:
/// its tip's radius, what the tip offset moves it out, and the width. More
/// than the tool's radius, its flank does not reach the chamfer's top. A tool
/// with no angle reaches nowhere.
pub fn chamfer_reach(tool: &ToolSpec, width: f64, tip_offset: f64) -> f64 {
    let half = tool.angle.unwrap_or(0.0).to_radians() / 2.0;
    if !(half > 0.0 && half < std::f64::consts::FRAC_PI_2) {
        return f64::INFINITY;
    }
    tool.tip_diameter / 2.0 + tip_offset.max(0.0) * half.tan() + width.max(0.0)
}
