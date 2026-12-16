//! The job's unit changed so that every formula and every variable comes to
//! exactly what it did ([`Job::change_unit`]): the unit it was is written
//! into what was read in it ([`crate::job::expr::unit`]), and what each comes
//! to is worked out before and after and compared, not trusted.
//!
//! A variable given as a plain number becomes a length (`38` the formula
//! `38mm`) where every reading of it in the job, in settings' formulas and in
//! other variables', followed through them, wants it as one, and its readers
//! go on reading its name. Where none does, it is left as it is; where some
//! do and some do not, it is left as it is and each reading that wants a
//! length multiplies it by the unit (`depth * 1mm`). A variable's formula is
//! the same: where every reading wants it as a length, its bare amounts are
//! pushed into as a setting's that is a length are.

use std::collections::{BTreeMap, BTreeSet};

use toml::Value as Toml;

use super::{
    ExpressionOf, Keeps, Names, Variable, VariableValues, is_name, name_power, put_as, setting_kind,
};
use crate::job::expr::unit::{Unwritten, Written, write_unit};
use crate::job::expr::{Amount, Expr, Value};
use crate::job::quantity::{self, Quantity};
use crate::job::{Job, LengthUnit};

/// A formula written again when the job's unit changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rewrite {
    /// Whose it is.
    pub of: ExpressionOf,
    /// The setting it is for, by its place (`passes.stepover`); empty for a
    /// variable's.
    pub setting: String,
    /// Its text before: a variable's number as it is written, as `38`.
    pub before: String,
    /// Its text after.
    pub after: String,
    /// Whether what it comes to was checked: not where it could not be
    /// worked out before (a fault, or a tool not chosen yet), so had
    /// nothing to keep.
    pub checked: bool,
}

/// A formula that would not have come to what it did.
#[derive(Debug, Clone, PartialEq)]
pub struct Unkept {
    /// Whose it is.
    pub of: ExpressionOf,
    /// The setting it is for; empty for a variable's.
    pub setting: String,
    /// Its text.
    pub before: String,
    /// The text it would have had.
    pub after: String,
    /// What it came to: a bare amount put into a length or a feed, or a
    /// variable that was to become a length, as that length in millimetres.
    pub was: Amount,
    /// What it would have come to, or why it could not have been worked out.
    pub would_be: Result<Amount, String>,
}

/// What changing the job's unit did, or would have done.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct UnitChange {
    /// The unit it was.
    pub from: LengthUnit,
    /// The unit asked for.
    pub to: LengthUnit,
    /// Each formula written again, variables' first, then in the order of
    /// [`Job::formulas`]: the job's, where the change was made; what they
    /// would have been, where it was not.
    pub rewritten: Vec<Rewrite>,
    /// The variables given as a plain number that became lengths, as `38`
    /// the formula `38mm`: each is among `rewritten` too.
    pub variables: Vec<String>,
    /// Every formula that could not be worked out before, with whose it is
    /// and its setting (empty for a variable): nothing to keep, so not
    /// checked; written again all the same where it could be read.
    pub unchecked: Vec<(ExpressionOf, String)>,
    /// Each formula that would not have come to what it did. Where there is
    /// any, the job was left exactly as it was.
    pub unkept: Vec<Unkept>,
}

impl UnitChange {
    /// Whether the job's unit was changed: nothing would have come to
    /// anything else.
    pub fn made(&self) -> bool {
        self.unkept.is_empty()
    }
}

/// How the formulas that read a variable take it
/// ([`Job::variable_readings`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// Every one as a length: a plain number in it is in the job's unit.
    Length,
    /// Every one as a plain number.
    Number,
    /// Some as a length, some not.
    Both,
    /// No formula reads it.
    Unread,
}

/// How near two amounts must be to be the same: of one power of length,
/// and within a billionth of the larger (of one, below one). A setting
/// keeps nine places ([`super::work_out`]), so a billionth of a millimetre
/// is below anything kept; and what writing the unit in moves is rounding
/// alone, as `(38 - 6) * 25.4` against `38 * 25.4 - 6 * 25.4`, some units
/// in the sixteenth place, a million times less.
const NEAR: f64 = 1e-9;

/// Whether `a` and `b` are the same amount, to [`NEAR`].
fn agree(a: Amount, b: Amount) -> bool {
    a.power == b.power
        && (a.value - b.value).abs() <= NEAR * a.value.abs().max(b.value.abs()).max(1.0)
}

/// What a formula that came to `was` in a job in `unit` millimetres must
/// come to after, taken as the power of length `want`: a bare amount taken
/// as a length is that length.
fn kept(was: Amount, want: Option<i32>, unit: f64) -> Amount {
    match want {
        Some(q) if was.power == 0 => Amount {
            value: was.value * unit.powi(q),
            power: q,
        },
        _ => was,
    }
}

/// `unit` as a formula writes it.
fn spelled(unit: LengthUnit) -> &'static str {
    match unit {
        LengthUnit::Mm => "mm",
        LengthUnit::Inch => "in",
    }
}

/// A variable as a formula's text: a number as it is written.
fn variable_text(v: &Variable) -> String {
    match v {
        Variable::Number(n) => format!("{n}"),
        Variable::Formula(text) => text.clone(),
    }
}

/// Whether each variable is now a length, by its name.
type Made<'a> = &'a dyn Fn(&str) -> bool;

/// The power of length every reading of a variable wants it as, where
/// every one wants it as the same: `None` where any reads it as it is, or
/// nothing reads it.
fn wanted(readings: Option<&Vec<Option<i32>>>) -> Option<i32> {
    let readings = readings?;
    let first = (*readings.first()?)?;
    readings.iter().all(|r| *r == Some(first)).then_some(first)
}

/// The power of length each reading of a variable wants it as, `None`
/// where it is read as it is, by the variable read.
type Readings = BTreeMap<String, Vec<Option<i32>>>;

/// Each reading in `written`, into `readings`, by the variable read.
fn note(readings: &mut Readings, written: Option<&Written>) {
    for r in written.iter().flat_map(|w| &w.readings) {
        readings.entry(r.name.clone()).or_default().push(r.length);
    }
}

/// One formula of a model's, a stock's, a setup's or an operation's.
struct Formula {
    of: ExpressionOf,
    /// Which of [`Job::formula_maps_mut`] it is in.
    map: usize,
    setting: String,
    text: String,
    /// 1 where its setting is a length or a feed.
    want: Option<i32>,
    /// What it comes to: `None` where it waits for a tool.
    came_to: Result<Option<Amount>, String>,
    /// What that puts into its setting, as working it out would, where it
    /// is a number setting.
    put: Option<Result<Toml, String>>,
    /// It written again, where asked and it can be read.
    written: Option<Written>,
}

/// What a formula is written again with, beside the job: the unit it was,
/// as written, and whether each variable is now a length.
#[derive(Clone, Copy)]
struct Writing<'a> {
    spelled: &'a str,
    made: Made<'a>,
}

/// Each of `thing`'s formulas, worked out with `names`, and written again
/// where `writing` is given; `map` the place of its formulas.
fn of_thing<T: Keeps>(
    thing: &T,
    of: &ExpressionOf,
    map: usize,
    names: &Names<'_>,
    writing: Option<Writing<'_>>,
    out: &mut Vec<Formula>,
) {
    let table = if thing.formulas().is_empty() {
        None
    } else {
        thing.table()
    };
    for (setting, text) in thing.formulas() {
        let want = quantity::of(T::SCOPE, setting)
            .is_some_and(Quantity::measured)
            .then_some(1);
        let came_to = names.amount(thing, text);
        let put = match (&came_to, &table) {
            (Ok(Some(a)), Some(table)) => setting_kind(thing, table, setting)
                .map(|(q, number)| put_as(*a, q, number, names.unit)),
            _ => None,
        };
        let written = writing.and_then(|w| {
            let value = |n: &str| names.value(thing, n);
            let variable =
                |n: &str| (names.variables.contains_key(n) && !is_name(n)).then(|| (w.made)(n));
            let with = Unwritten {
                value: &value,
                power: &name_power,
                unit: names.unit,
                spelled: w.spelled,
                variable: &variable,
            };
            write_unit(text, &with, want)
        });
        out.push(Formula {
            of: of.clone(),
            map,
            setting: setting.clone(),
            text: text.clone(),
            want,
            came_to,
            put,
            written,
        });
    }
}

impl Job {
    /// Change the job's unit to `to`, writing the unit it was into every
    /// formula and variable where an amount was read in it, so each comes to
    /// exactly what it did: `stock_height - 6` with `stock_height = 38` in a
    /// job in millimetres becomes `stock_height - 6mm` with `stock_height =
    /// "38mm"`. A formula that reads nothing in the job's unit is not
    /// touched; a job with none has its unit changed and nothing else.
    ///
    /// Every formula and variable is worked out before and after and
    /// compared, value and power of length, to a billionth of the larger (of
    /// one, below one), and what each setting's formula puts into it, to the
    /// ninth place it keeps, exactly: where any would have come to anything
    /// else, the job is left exactly as it was and [`UnitChange::unkept`]
    /// says which, and what each would have come to.
    /// One that could not be worked out before is written again by the same
    /// rule and listed as unchecked. Changing to the unit it has does
    /// nothing.
    pub fn change_unit(&mut self, to: LengthUnit) -> UnitChange {
        let from = self.unit;
        let mut change = UnitChange {
            from,
            to,
            rewritten: Vec::new(),
            variables: Vec::new(),
            unchecked: Vec::new(),
            unkept: Vec::new(),
        };
        if to == from {
            return change;
        }
        let spelled = spelled(from);
        let unit = from.millimetres();
        let values = self.variable_values();
        let (_, wants) = self.readings(&values);
        let made = |n: &str| wants.get(n).is_some_and(Option::is_some);
        let writing = Writing {
            spelled,
            made: &made,
        };

        // Written again, with what each variable now is.
        let mut new = self.clone();
        new.unit = to;
        let mut variable_texts: BTreeMap<&str, (String, String)> = BTreeMap::new();
        for (name, v) in &self.variables {
            let want = wants.get(name).copied().flatten();
            let before = variable_text(v);
            let checked = matches!(values.get(name), Some(Ok(_)));
            let Some(w) = self.write_variable(&before, &values, want, writing) else {
                continue;
            };
            if w.text != before {
                new.variables
                    .insert(name.clone(), Variable::Formula(w.text.clone()));
                if matches!(v, Variable::Number(_)) {
                    change.variables.push(name.clone());
                }
                change.rewritten.push(Rewrite {
                    of: ExpressionOf::Variable(name.clone()),
                    setting: String::new(),
                    before: before.clone(),
                    after: w.text.clone(),
                    checked,
                });
            }
            variable_texts.insert(name, (before, w.text));
        }
        let formulas = self.formulas_of(&values, Some(writing));
        {
            let mut maps = new.formula_maps_mut();
            for f in &formulas {
                let Some(w) = &f.written else {
                    continue;
                };
                if w.text == f.text {
                    continue;
                }
                if let Some(map) = maps.get_mut(f.map) {
                    map.insert(f.setting.clone(), w.text.clone());
                }
                change.rewritten.push(Rewrite {
                    of: f.of.clone(),
                    setting: f.setting.clone(),
                    before: f.text.clone(),
                    after: w.text.clone(),
                    checked: matches!(f.came_to, Ok(Some(_))),
                });
            }
        }

        // Checked: each comes to what it did.
        let new_values = new.variable_values();
        for (name, was) in &values {
            let of = ExpressionOf::Variable(name.clone());
            let Ok(was) = was else {
                change.unchecked.push((of, String::new()));
                continue;
            };
            let was = kept(*was, wants.get(name).copied().flatten(), unit);
            let now = new_values
                .get(name)
                .cloned()
                .unwrap_or_else(|| Err("it is gone".into()));
            if !now.as_ref().is_ok_and(|now| agree(was, *now)) {
                let (before, after) = variable_texts
                    .get(name.as_str())
                    .cloned()
                    .unwrap_or_default();
                change.unkept.push(Unkept {
                    of,
                    setting: String::new(),
                    before,
                    after,
                    was,
                    would_be: now,
                });
            }
        }
        let after = new.formulas_of(&new_values, None);
        for (f, g) in formulas.iter().zip(&after) {
            let Ok(Some(was)) = f.came_to else {
                change.unchecked.push((f.of.clone(), f.setting.clone()));
                continue;
            };
            let was = kept(was, f.want, unit);
            let now = match &g.came_to {
                Ok(Some(now)) => Ok(*now),
                Ok(None) => Err("it waits for a tool".into()),
                Err(e) => Err(e.clone()),
            };
            // And what it puts into its setting the same, to the last place
            // kept, so nothing worked out from it moves.
            if !now.as_ref().is_ok_and(|now| agree(was, *now)) || f.put != g.put {
                change.unkept.push(Unkept {
                    of: f.of.clone(),
                    setting: f.setting.clone(),
                    before: f.text.clone(),
                    after: g.text.clone(),
                    was,
                    would_be: now,
                });
            }
        }
        if change.made() {
            *self = new;
        }
        change
    }

    /// How every formula of the job reads each variable, by name, as
    /// changing the job's unit would find ([`Job::change_unit`]): as a
    /// length or as a number. What each variable is, is not changed.
    pub fn variable_readings(&self) -> BTreeMap<String, Reading> {
        let (readings, _) = self.readings(&self.variable_values());
        self.variables
            .keys()
            .map(|name| {
                let r = readings.get(name).map_or(&[][..], Vec::as_slice);
                let reading = if r.is_empty() {
                    Reading::Unread
                } else if r.iter().all(|q| *q == Some(1)) {
                    Reading::Length
                } else if r.iter().all(Option::is_none) {
                    Reading::Number
                } else {
                    Reading::Both
                };
                (name.clone(), reading)
            })
            .collect()
    }

    /// Each reading of each variable, by the variable read, and the power
    /// of length each is to become where the job's unit changes: the
    /// settings' formulas' readings, then the variables', each once all
    /// that read it are known ([`Job::variable_wants`]).
    fn readings(&self, values: &VariableValues) -> (Readings, BTreeMap<String, Option<i32>>) {
        let mut readings = Readings::new();
        let none_made = |_: &str| false;
        let first = Writing {
            spelled: spelled(self.unit),
            made: &none_made,
        };
        for f in self.formulas_of(values, Some(first)) {
            note(&mut readings, f.written.as_ref());
        }
        let wants = self.variable_wants(values, &mut readings, first);
        (readings, wants)
    }

    /// Every formula of the job's models, parts, stocks, setups and operations, in
    /// the order of [`Job::formula_maps_mut`], worked out with `values`, and
    /// written again where `writing` is given.
    fn formulas_of(&self, values: &VariableValues, writing: Option<Writing<'_>>) -> Vec<Formula> {
        let names = Names {
            variables: values,
            tolerance: self.tolerance,
            unit: self.mm_per_unit(),
            tool: None,
        };
        let mut out = Vec::new();
        let mut map = 0;
        for m in &self.models {
            of_thing(
                m,
                &ExpressionOf::Model(m.name.clone()),
                map,
                &names,
                writing,
                &mut out,
            );
            map += 1;
        }
        for layout in &self.layouts {
            for (index, part) in layout.parts.iter().enumerate() {
                let of = ExpressionOf::Part {
                    layout: layout.name.clone(),
                    index,
                    model: part.model.clone(),
                };
                of_thing(part, &of, map, &names, writing, &mut out);
                map += 1;
            }
            for s in &layout.stocks {
                let of = ExpressionOf::Stock {
                    layout: layout.name.clone(),
                    stock: s.name.clone(),
                };
                of_thing(s, &of, map, &names, writing, &mut out);
                map += 1;
            }
        }
        for setup in &self.setups {
            let of = ExpressionOf::Setup(setup.name.clone());
            of_thing(setup, &of, map, &names, writing, &mut out);
            map += 1;
            for (index, op) in setup.operations.iter().enumerate() {
                let of = ExpressionOf::Operation {
                    setup: setup.name.clone(),
                    index,
                };
                let names = Names {
                    tool: self.tool_for(op),
                    ..names
                };
                of_thing(op, &of, map, &names, writing, &mut out);
                map += 1;
            }
        }
        out
    }

    /// The formulas of each model, each layout's parts and stocks, each
    /// setup and operation, in that order, each setup's operations after it.
    fn formula_maps_mut(&mut self) -> Vec<&mut BTreeMap<String, String>> {
        let mut out: Vec<&mut BTreeMap<String, String>> = Vec::new();
        out.extend(self.models.iter_mut().map(|m| &mut m.expressions));
        for layout in &mut self.layouts {
            out.extend(layout.parts.iter_mut().map(|p| &mut p.expressions));
            out.extend(layout.stocks.iter_mut().map(|s| &mut s.expressions));
        }
        for setup in &mut self.setups {
            out.push(&mut setup.expressions);
            out.extend(setup.operations.iter_mut().map(|o| &mut o.expressions));
        }
        out
    }

    /// A variable's `text` written again, taken as the power of length
    /// `want` where it is bare.
    fn write_variable(
        &self,
        text: &str,
        values: &VariableValues,
        want: Option<i32>,
        writing: Writing<'_>,
    ) -> Option<Written> {
        let value = |n: &str| match values.get(n) {
            Some(Ok(a)) => Some(Value::Number(*a)),
            _ => (n == "tolerance").then(|| Value::length(self.tolerance)),
        };
        let variable = |n: &str| (values.contains_key(n) && !is_name(n)).then(|| (writing.made)(n));
        let with = Unwritten {
            value: &value,
            power: &|_| None,
            unit: self.mm_per_unit(),
            spelled: writing.spelled,
            variable: &variable,
        };
        write_unit(text, &with, want)
    }

    /// The power of length each variable is to become, by name, `None`
    /// where it is to stay as it is: as every reading of it wants
    /// ([`wanted`]), the settings' readings in `readings` already. Each is
    /// decided once every variable that reads it is, its own formula's
    /// readings then noted; those in a loop, which cannot be worked out,
    /// stay as they are.
    fn variable_wants(
        &self,
        values: &VariableValues,
        readings: &mut Readings,
        writing: Writing<'_>,
    ) -> BTreeMap<String, Option<i32>> {
        // The variables that read each.
        let mut readers: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for (name, v) in &self.variables {
            if let Variable::Formula(text) = v
                && let Ok(e) = Expr::parse(text)
            {
                for (n, _) in e.names() {
                    if let Some((k, _)) = self.variables.get_key_value(n) {
                        readers.entry(k.as_str()).or_default().insert(name.as_str());
                    }
                }
            }
        }
        let mut wants = BTreeMap::new();
        let mut pending: BTreeSet<&str> = self.variables.keys().map(String::as_str).collect();
        while !pending.is_empty() {
            let mut ready: Vec<&str> = pending
                .iter()
                .copied()
                .filter(|v| {
                    readers
                        .get(v)
                        .is_none_or(|r| r.iter().all(|w| !pending.contains(w)))
                })
                .collect();
            if ready.is_empty() {
                // A loop: those in it cannot be worked out.
                ready = pending
                    .iter()
                    .copied()
                    .filter(|v| !matches!(values.get(*v), Some(Ok(_))))
                    .collect();
            }
            if ready.is_empty() {
                ready = pending.iter().copied().collect();
            }
            for v in ready {
                pending.remove(v);
                let want = wanted(readings.get(v));
                wants.insert(v.to_string(), want);
                if let Some(var) = self.variables.get(v) {
                    let w = self.write_variable(&variable_text(var), values, want, writing);
                    note(readings, w.as_ref());
                }
            }
        }
        wants
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests;
