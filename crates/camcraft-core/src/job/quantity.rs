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
//! libraries' too, or the job's own. An operation's are its settings'
//! entries' ([`super::entries`]). The test beside this holds the tables to
//! the record of the format's keys (`job-defaults`), so a number setting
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

use Quantity::{Angle, Count, Length, Ratio, Time};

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

/// What the parts of a pick measure, for each setting of picks: its place
/// in the list of a face's or an edge's, and the point picked on it.
const PICKED: &[(&str, Quantity)] = &[("index", Count), ("at", Length)];

/// The number settings of the strategies whose own settings have no entry
/// yet ([`super::entries::UNDECLARED`]): each goes as its strategies are
/// declared, and the list with the last.
const UNDECLARED: &[(&str, Quantity)] = &[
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
    ("inner_radius", Length),
    ("lift_height", Length),
    ("max_angle", Angle),
    ("min_cutting_radius", Length),
    ("min_ring_length", Length),
    ("outer_radius", Length),
    ("overthickness", Length),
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
    ("spot", Length),
    ("stay_down_clearance", Length),
    ("stay_down_level", Ratio),
    ("stepdowns", Count),
    ("stepovers", Count),
    ("tip_offset", Length),
    ("width", Length),
];

/// What the operation's setting at `key`, each place in a list left out,
/// measures: as its entry says ([`super::entries`]), or the part of a pick
/// it is.
fn operation(key: &str) -> Option<Quantity> {
    if let Some(q) = super::entries::all()
        .find(|e| e.path == key)
        .and_then(super::entries::Entry::quantity)
    {
        return Some(q);
    }
    if let Some((picks, part)) = key.rsplit_once('.')
        && super::entries::all().any(|e| e.path == picks && e.kind == super::entries::Kind::Picks)
    {
        return PICKED.iter().find(|(p, _)| *p == part).map(|(_, q)| *q);
    }
    UNDECLARED.iter().find(|(p, _)| *p == key).map(|(_, q)| *q)
}

/// Every operation's setting a formula may set, by its place, and what it
/// measures: each number its entry declares, and the parts of each pick.
fn operation_settings() -> Vec<(String, Quantity)> {
    let mut out: Vec<(String, Quantity)> = Vec::new();
    let mut add = |path: String, q: Quantity| {
        if !out.iter().any(|(p, _)| *p == path) {
            out.push((path, q));
        }
    };
    for e in super::entries::all() {
        if let Some(q) = e.quantity() {
            add(e.path.to_string(), q);
        }
        if e.kind == super::entries::Kind::Picks {
            for (part, q) in PICKED {
                add(format!("{}.{part}", e.path), *q);
            }
        }
    }
    for (path, q) in UNDECLARED {
        add((*path).to_string(), *q);
    }
    out
}

/// Every setting of `scope` a formula may set, by its place with each place
/// in a list left out, and what it measures: an operation's from its
/// settings' entries ([`super::entries`]).
pub fn settings(scope: Scope) -> Vec<(String, Quantity)> {
    let table = match scope {
        Scope::Model => MODEL,
        Scope::Stock => STOCK,
        Scope::Setup => SETUP,
        Scope::Operation => return operation_settings(),
    };
    table.iter().map(|(p, q)| ((*p).to_string(), *q)).collect()
}

/// What the setting at `path` of a `scope` measures, a place in a list
/// among its parts (`size.2`); `None` where no formula may set it.
pub fn of(scope: Scope, path: &str) -> Option<Quantity> {
    let key = general(path);
    let table = match scope {
        Scope::Model => MODEL,
        Scope::Stock => STOCK,
        Scope::Setup => SETUP,
        Scope::Operation => return operation(&key),
    };
    table.iter().find(|(p, _)| *p == key).map(|(_, q)| *q)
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
