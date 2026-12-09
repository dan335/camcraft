//! What a thing's formulas may read and come to, for its form's fields to
//! keep them ([`crate::ui::field::formula`]), and what a formula or a
//! variable comes to, as the app shows it.
//!
//! Every number field of a stock, a model, a setup or an operation may keep a
//! formula. It reads the job's variables, first, and the tolerance; an
//! operation's reads its tool's sizes and its own settings too. A bare
//! number in it is in the job's unit ([decision 0078]).
//!
//! [decision 0078]: ../../../../docs/decisions/0078-variables-and-the-jobs-unit.md

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use camcraft_core::job::expr::{Amount, Value};
use camcraft_core::job::quantity::{Quantity, Scope};
use camcraft_core::job::{
    EXPRESSION_NAMES, ExpressionOf, Job, Keeps, Reading, ToolSpec, Trial, VariableValues,
    formula_setting,
};

use crate::document::Document;
use crate::ui::field::formula::{Owner, Reads};
use crate::ui::measure::Measure;

/// A form's formulas: why any cannot be worked out, what they may read, and
/// what they are of.
#[derive(Clone)]
pub struct Formulas {
    /// Why each that cannot be worked out cannot, by setting.
    pub faults: Vec<(String, String)>,
    /// What they may read.
    pub reads: Rc<Reads>,
    /// The thing they are of, as it is now, tried with the job's variables.
    pub owner: Rc<dyn Owner>,
}

impl Formulas {
    /// The faults by setting, those under `prefix` (`transform.`) without it.
    pub fn faults_under(&self, prefix: &str) -> HashMap<String, String> {
        self.faults
            .iter()
            .filter_map(|(k, v)| Some((k.strip_prefix(prefix)?.to_string(), v.clone())))
            .collect()
    }
}

/// A thing that keeps formulas, as it is now, and what its formulas are
/// worked out with.
struct Of<T> {
    thing: T,
    trial: Trial,
}

impl<T: Keeps> Owner for Of<T> {
    fn keeps(&self, setting: &str) -> Option<Quantity> {
        formula_setting(&self.thing, setting)
    }

    fn tries(&self, setting: &str, text: &str) -> Result<Option<f64>, String> {
        self.trial.formula(&self.thing, setting, text)
    }

    fn reads(&self, name: &str) -> Option<Amount> {
        match self.trial.value(&self.thing, name)? {
            Value::Number(a) => Some(a),
            Value::Text(_) | Value::Bool(_) => None,
        }
    }
}

/// The formulas of `thing`, which is `of` in `doc`, `tool` its tool where it
/// is an operation, their values shown in `m`.
pub fn of<T: Keeps + Clone + 'static>(
    doc: &Document,
    of: &ExpressionOf,
    thing: &T,
    tool: Option<&ToolSpec>,
    m: Measure,
) -> Formulas {
    let trial = doc.job.trial(tool);
    let reads = Rc::new(reads(&doc.job, trial.variables(), T::SCOPE, m));
    Formulas {
        faults: doc.faults_of(of),
        reads,
        owner: Rc::new(Of {
            thing: thing.clone(),
            trial,
        }),
    }
}

/// What a formula of a `scope` in `job` may read, `values` what the job's
/// variables come to, shown in `m`: the variables, each with what it comes
/// to, then the names it may read beside them.
pub fn reads(job: &Job, values: &VariableValues, scope: Scope, m: Measure) -> Reads {
    let readings = job.variable_readings();
    let variables = values
        .iter()
        .map(|(name, v)| {
            let shown = match v {
                Ok(a) => variable_amount_text(job, readings.get(name).copied(), *a, m),
                Err(_) => "cannot be worked out".into(),
            };
            (name.clone(), shown)
        })
        .collect();
    let names = EXPRESSION_NAMES
        .iter()
        .filter(|(name, _)| scope == Scope::Operation || *name == "tolerance")
        .map(|(name, what)| ((*name).to_string(), (*what).to_string()))
        .collect();
    Reads {
        variables,
        names,
        unit: job.unit,
    }
}

/// What a variable's formula may read: the job's other variables and the
/// tolerance.
pub fn variable_reads(job: &Job, values: &VariableValues, own: &str, m: Measure) -> Reads {
    let mut r = reads(job, values, Scope::Stock, m);
    r.variables.retain(|(n, _)| n != own);
    r
}

/// What `a` is, as the app shows it in `m`: a length in its unit, a bare
/// number plainly, anything else with its millimetres to its power.
pub fn amount_text(a: Amount, m: Measure) -> String {
    match a.power {
        0 => trimmed(a.value),
        1 => m.length_trimmed(a.value),
        p => format!("{} mm^{p}", trimmed(a.value)),
    }
}

/// What a variable of `job` comes to, `a`, as the app shows it in `m`: as
/// [`amount_text`], but a plain number every formula that reads it reads as
/// a length is shown as that length, in the job's unit, as they read it.
/// What the variable is, is not changed.
pub fn variable_amount_text(job: &Job, reading: Option<Reading>, a: Amount, m: Measure) -> String {
    if a.power == 0 && reading == Some(Reading::Length) {
        amount_text(Amount::length(a.value * job.unit.millimetres()), m)
    } else {
        amount_text(a, m)
    }
}

/// A bare number to six significant places, no trailing zeros.
fn trimmed(v: f64) -> String {
    let text = format!("{v:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.to_string()
    }
}

/// The formulas a form's thing keeps under its own `expressions`, as its
/// file has them.
pub fn given_in(table: &toml::Table) -> BTreeMap<String, String> {
    table
        .get("expressions")
        .and_then(toml::Value::as_table)
        .map(|t| {
            t.iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    /// A length shows in the app's unit, a bare number as it is.
    #[test]
    fn amounts_show_in_the_apps_unit() {
        assert_eq!(
            amount_text(Amount::length(38.1), Measure::Metric),
            "38.1 mm"
        );
        assert_eq!(
            amount_text(Amount::length(38.1), Measure::Imperial),
            "1.5 in"
        );
        assert_eq!(amount_text(Amount::plain(1.5), Measure::Metric), "1.5");
        assert_eq!(amount_text(Amount::plain(2.0), Measure::Imperial), "2");
        assert_eq!(
            amount_text(Amount::plain(1.0 / 3.0), Measure::Metric),
            "0.333333"
        );
    }

    /// The variables come first; a stock's formula may read the tolerance
    /// and no operation's names.
    #[test]
    fn variables_come_first() {
        let mut job = Job::default();
        job.variables.insert(
            "stock_height".into(),
            camcraft_core::job::Variable::Number(1.5),
        );
        let values = job.variable_values();
        let h = reads(&job, &values, Scope::Stock, Measure::Metric);
        assert_eq!(h.variables[0].0, "stock_height");
        assert!(h.variables[0].1.contains("1.5"));
        assert!(h.names.iter().any(|(n, _)| n == "tolerance"));
        assert!(!h.names.iter().any(|(n, _)| n == "tool_diameter"));
        let op = reads(&job, &values, Scope::Operation, Measure::Metric);
        assert!(op.names.iter().any(|(n, _)| n == "tool_diameter"));
        assert_eq!(h.unit, camcraft_core::job::LengthUnit::Mm);
        let own = variable_reads(&job, &values, "stock_height", Measure::Metric);
        assert!(own.variables.is_empty(), "a variable does not read itself");
    }
}
