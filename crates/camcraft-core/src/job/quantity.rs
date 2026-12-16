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
    /// A number by which another is taken: a model's scale.
    Ratio,
    /// A share of a whole, in percent.
    Percent,
    /// How fast the edge of a tool goes through the material, in metres a
    /// minute: a tool's and a library's, never a formula's.
    SurfaceSpeed,
    /// How fast a machine gathers speed, in mm/s²: a machine's.
    Acceleration,
    /// How heavy a material is for its size, in kg/m³: a material's.
    Density,
    /// A spindle's power, in kW: a machine's.
    Power,
    /// How thick a chip each tooth takes, in millimetres: a tool's.
    ChipLoad,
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
    /// A model: a box's size, which body of its file.
    Model,
    /// A part of a layout: where it is put, its copies on a sheet and their
    /// turns.
    Part,
    /// A stock, or a sheet.
    Stock,
    /// A setup: its work zero.
    Setup,
    /// An operation: its own settings, its strategy's among them.
    Operation,
}

use Quantity::{Angle, Count, Length, Ratio};

/// A model's.
const MODEL: &[(&str, Quantity)] = &[
    ("box", Length),
    ("shape.diameter", Length),
    ("shape.outer", Length),
    ("shape.inner", Length),
    ("shape.bottom", Length),
    ("shape.top", Length),
    ("shape.height", Length),
    ("shape.length", Length),
    ("shape.width", Length),
    ("body", Count),
    ("rotation", Angle),
    ("scale", Ratio),
];

/// A part's.
const PART: &[(&str, Quantity)] = &[
    ("transform.position", Length),
    ("transform.rotation", Angle),
    ("transform.scale", Ratio),
    ("copies", Count),
    ("turns.step", Angle),
    ("repeat.across", Count),
    ("repeat.down", Count),
    ("repeat.gap", Length),
];

/// A stock's, of each kind. Not its material's.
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
    None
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
    out
}

/// Every setting of `scope` a formula may set, by its place with each place
/// in a list left out, and what it measures: an operation's from its
/// settings' entries ([`super::entries`]).
pub fn settings(scope: Scope) -> Vec<(String, Quantity)> {
    let table = match scope {
        Scope::Model => MODEL,
        Scope::Part => PART,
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
        Scope::Part => PART,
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
