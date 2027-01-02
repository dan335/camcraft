//! What an operation was given that its strategy does not read ([decision
//! 0144]).
//!
//! Every operation has every setting of its sections, and its strategy reads
//! those [`StrategySpec::uses`](super::StrategySpec::uses) says. A file that
//! gives it another is read and cuts as if it did not, so it is told. Each
//! setting's entry says where it is read ([`Entry::read_where`]), so there is
//! one place for it.
//!
//! What the app writes by itself is not something a person gave: what a new
//! operation starts with, in either unit, and what a preset gives, which an
//! operation keeps after the preset is changed or taken away, so nothing in a
//! job says where it came from. Neither is told.
//!
//! [decision 0144]: ../../../docs/decisions/0144-what-a-job-is-told-it-does-not-do.md

use toml::{Table, Value};

use super::entries::{self, Entry};
use super::settings::at;
use super::{
    Heights, LengthUnit, Linking, MachiningBoundary, Operation, Outline, Passes, Preset,
    StockToLeave, StrategySpec,
};

impl Operation {
    /// Each setting it was given that it does not read, in the entries'
    /// order: a group given as a whole for everything in it.
    pub fn unread(&self) -> Vec<&'static Entry> {
        let strategy = self.strategy.name();
        let given = table(self);
        let mut by_itself: Vec<Table> = Vec::new();
        let mut preset: [Table; 2] = Default::default();
        let mut out: Vec<&'static Entry> = Vec::new();
        for e in entries::all().filter(|e| e.of.has(strategy) && !e.reads(self)) {
            let Some(value) = at(&given, e.path) else {
                continue;
            };
            // Worked out once, for an operation that has any to ask of.
            if by_itself.is_empty() {
                by_itself = self.as_made();
                preset = [1.0, 2.0].map(|v| {
                    let mut op = self.clone();
                    op.apply_preset(&Preset::of_every(v));
                    table(&op)
                });
            }
            let [one, other] = &preset;
            let person = by_itself.iter().all(|t| at(t, e.path) != Some(value))
                && at(one, e.path) == at(other, e.path);
            let within = |group: &&Entry| {
                e.path
                    .strip_prefix(group.path)
                    .is_some_and(|rest| rest.starts_with('.'))
            };
            if person && !out.iter().any(within) {
                out.push(e);
            }
        }
        out
    }

    /// An operation of its strategy as a file that leaves everything out has
    /// it, and as the app makes one in a job in each unit.
    fn as_made(&self) -> Vec<Table> {
        let strategy = StrategySpec::named(self.strategy.name()).unwrap_or(self.strategy);
        let fresh = Operation::new(String::new(), strategy);
        let left_out = Operation {
            strategy,
            outline: Outline::default(),
            boundary: MachiningBoundary::default(),
            heights: Heights::default(),
            passes: Passes::default(),
            linking: Linking::default(),
            ..fresh.clone()
        };
        let mut inches = fresh.clone();
        inches.fit_unit(LengthUnit::Inch);
        [left_out, fresh, inches].iter().map(table).collect()
    }
}

impl Preset {
    /// One that gives every setting a preset can, each `value`, small and
    /// whole: two of them differ in everything a preset sets.
    pub fn of_every(value: f64) -> Self {
        Self {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            rpm: Some(value as u32),
            feed: Some(value),
            plunge_feed: Some(value),
            ramp_feed: Some(value),
            ramp_angle: Some(value),
            stepdown: Some(value),
            stepover: Some(value),
            stock_to_leave: Some(StockToLeave {
                radial: value,
                axial: value,
            }),
            ..Self::default()
        }
    }
}

/// `op` as a job file has it, its sections written even where all of one is
/// left out, so that a value written at its default is found at it.
fn table(op: &Operation) -> Table {
    let mut out = Table::try_from(op).unwrap_or_default();
    for (name, section) in [
        ("boundary", Table::try_from(op.boundary)),
        ("heights", Table::try_from(&op.heights)),
        ("passes", Table::try_from(&op.passes)),
        ("linking", Table::try_from(&op.linking)),
    ] {
        out.insert(name.into(), Value::Table(section.unwrap_or_default()));
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
