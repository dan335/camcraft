//! What each number setting a formula may set measures: a length, a feed, an
//! angle, a count. Only a length and a feed are in the job's unit, so only
//! they take a bare number a formula comes to in it
//! ([`crate::job::expr::Amount::for_setting`]).
//!
//! A setting is named by its place in the job file ([`super::settings`]),
//! each place in a list left out (`surfaces.group.radial` for
//! `surfaces.group.0.radial`, `transform.position` for
//! `transform.position.2`). A setting no table here names is one no formula
//! may set: a tool's, a machine's or a material's, whose formats are the
//! libraries' too, or the job's own. The test beside this holds the tables
//! to the record of the format's keys (`job-defaults`), so a number setting
//! added to a stock, model, setup or operation and left out of them fails it.

use serde::{Deserialize, Serialize};

/// What a number setting measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Quantity {
    /// A length, in millimetres in the job file.
    Length,
    /// A feed, in mm/min in the job file.
    Feed,
    /// An angle, in degrees.
    Angle,
    /// How many of something.
    Count,
    /// A spindle speed, in rev/min.
    Speed,
    /// A time, in seconds.
    Time,
    /// A number by which another is taken: a scale, a percentage.
    Ratio,
}

impl Quantity {
    /// Whether it is in the job's unit: a length, or a feed (the job's unit a
    /// minute).
    pub fn measured(self) -> bool {
        matches!(self, Self::Length | Self::Feed)
    }
}

/// The kinds of thing that keep formulas for their settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Scope {
    /// A model: a box's size, where it is put.
    Model,
    /// A stock, or a sheet.
    Stock,
    /// A setup: its work zero.
    Setup,
    /// An operation: its own settings, its strategy's among them.
    Operation,
}

use Quantity::{Angle, Count, Feed, Length, Ratio, Speed, Time};

/// A model's.
const MODEL: &[(&str, Quantity)] = &[
    ("box", Length),
    ("transform.position", Length),
    ("transform.rotation", Angle),
    ("transform.scale", Ratio),
];

/// A stock's, of each kind, and a sheet's parts'. Not its material's.
const STOCK: &[(&str, Quantity)] = &[
    ("margin", Length),
    ("below", Length),
    ("size", Length),
    ("x.offset", Length),
    ("y.offset", Length),
    ("z.offset", Length),
    ("x.coordinate", Length),
    ("y.coordinate", Length),
    ("z.coordinate", Length),
    ("corner", Length),
    ("spacing", Length),
    ("border", Length),
    ("rotation.step", Angle),
    ("parts.copies", Count),
    ("parts.rotation.step", Angle),
];

/// A setup's: its work zero.
const SETUP: &[(&str, Quantity)] = &[
    ("origin.offset", Length),
    ("origin.point.index", Count),
    ("origin.point.at", Length),
];

/// An operation's, every strategy's own settings among them, where a name
/// means the same whichever strategy has it.
const OPERATION: &[(&str, Quantity)] = &[
    // What it machines.
    ("selection.faces.index", Count),
    ("selection.faces.at", Length),
    ("selection.edges.index", Count),
    ("selection.edges.at", Length),
    ("surfaces.group.radial", Length),
    ("surfaces.group.axial", Length),
    ("surfaces.group.faces.index", Count),
    ("surfaces.group.faces.at", Length),
    ("boundary.margin", Length),
    // Heights.
    ("heights.clearance.offset", Length),
    ("heights.retract.offset", Length),
    ("heights.top.offset", Length),
    ("heights.bottom.offset", Length),
    // Passes.
    ("passes.stepover", Length),
    ("passes.stepdown", Length),
    ("passes.fine_stepdown", Length),
    ("passes.feed", Feed),
    ("passes.max_cut_step", Length),
    ("passes.rpm", Speed),
    ("passes.smoothing_tolerance", Length),
    ("passes.stock_to_leave.radial", Length),
    ("passes.stock_to_leave.axial", Length),
    ("passes.holder.shank_clearance", Length),
    ("passes.holder.holder_clearance", Length),
    ("passes.tabs.width", Length),
    ("passes.tabs.height", Length),
    ("passes.tabs.spacing", Length),
    ("passes.finishing.passes", Count),
    ("passes.finishing.stepover", Length),
    ("passes.finishing.feed", Feed),
    ("passes.feed_optimization.max_directional_change", Angle),
    ("passes.feed_optimization.reduced_feed_radius", Length),
    ("passes.feed_optimization.reduced_feed_distance", Length),
    ("passes.feed_optimization.reduced_feed", Feed),
    // Linking.
    ("linking.retract_feed", Feed),
    ("linking.plunge_feed", Feed),
    ("linking.safe_distance", Length),
    ("linking.stay_down", Length),
    ("linking.lead_radius", Length),
    ("linking.ramp_angle", Angle),
    ("linking.ramp_feed", Feed),
    ("linking.helix_diameter", Length),
    ("linking.ramp_stepdown", Length),
    ("linking.leads.radius", Length),
    ("linking.leads.sweep", Angle),
    ("linking.leads.straight", Length),
    ("linking.leads.vertical", Length),
    // The strategies' own.
    ("angle", Angle),
    ("angle_from", Angle),
    ("angle_to", Angle),
    ("axial_offset", Length),
    ("backoff_distance", Length),
    ("bitangency_angle", Angle),
    ("break_through", Length),
    ("centre", Length),
    ("clearance", Length),
    ("depth", Length),
    ("dwell", Time),
    ("finishing_overlap", Length),
    ("ignore_stock_less_than", Length),
    ("inner_radius", Length),
    ("lift_height", Length),
    ("max_angle", Angle),
    ("max_shallow_stepover", Length),
    ("min_axial_engagement", Length),
    ("min_cutting_radius", Length),
    ("min_flat_stepdown", Length),
    ("min_ring_length", Length),
    ("min_shallow_stepdown", Length),
    ("outer_radius", Length),
    ("overthickness", Length),
    ("padding_back", Length),
    ("padding_front", Length),
    ("padding_left", Length),
    ("padding_right", Length),
    ("pass_extension", Length),
    ("peck", Length),
    ("pitch", Length),
    ("pitch_diameter_offset", Length),
    ("ramp_angle", Angle),
    ("ramp_clearance_height", Length),
    ("sharp_corner_angle", Angle),
    ("slope_from", Angle),
    ("slope_to", Angle),
    ("slot_width", Length),
    ("split", Angle),
    ("spot", Length),
    ("stay_down_clearance", Length),
    ("stay_down_level", Ratio),
    ("stepdowns", Count),
    ("stepovers", Count),
    ("stock_offset", Length),
    ("tip_offset", Length),
    ("width", Length),
];

/// Every setting of `scope` a formula may set, by its place with each place
/// in a list left out, and what it measures.
pub fn settings(scope: Scope) -> &'static [(&'static str, Quantity)] {
    match scope {
        Scope::Model => MODEL,
        Scope::Stock => STOCK,
        Scope::Setup => SETUP,
        Scope::Operation => OPERATION,
    }
}

/// What the setting at `path` of a `scope` measures, a place in a list
/// among its parts (`size.2`); `None` where no formula may set it.
pub fn of(scope: Scope, path: &str) -> Option<Quantity> {
    let key = general(path);
    settings(scope)
        .iter()
        .find(|(p, _)| *p == key)
        .map(|(_, q)| *q)
}

/// `path` with each place in a list left out: `surfaces.group.0.radial` is
/// `surfaces.group.radial`.
pub fn general(path: &str) -> String {
    path.split('.')
        .filter(|k| k.parse::<usize>().is_err())
        .collect::<Vec<_>>()
        .join(".")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
