//! What a setting's formula may read, as a field that keeps one lists it, and
//! what a formula or a variable comes to, as the app shows it.
//!
//! Every number field of a stock, a model, a setup or an operation may keep a
//! formula ([`crate::ui::defaults::Defaults::formulas`]). It reads the job's
//! variables, first, and the tolerance; an operation's reads its tool's sizes
//! and its own settings too. A bare number in it is in the job's unit, which
//! may not be the unit the app shows: its hover says which
//! ([decision 0078]).
//!
//! [decision 0078]: ../../../../docs/decisions/0078-variables-and-the-jobs-unit.md

use std::rc::Rc;

use camcraft_core::job::expr::Amount;
use camcraft_core::job::quantity::{Quantity, Scope};
use camcraft_core::job::{EXPRESSION_NAMES, ExpressionOf, Job, Keeps, LengthUnit, formula_setting};

use crate::document::Document;
use crate::ui::measure::Measure;

/// What a formula of one kind of thing may read, as its field's hover lists
/// it.
#[derive(Debug, Clone, PartialEq)]
pub struct FormulaHelp {
    /// Each name it may read, and what it is: the job's variables first, each
    /// with what it comes to.
    pub names: Vec<(String, String)>,
    /// What a bare number in it is: "millimetres, the job's unit".
    pub unit: String,
}

/// What the setting at a place measures, where it may keep a formula.
pub type Keeping = Rc<dyn Fn(&str) -> Option<Quantity>>;

/// A form's formulas: why any cannot be worked out, what they may read, and
/// which settings may keep one.
#[derive(Clone)]
pub struct Formulas {
    /// Why each that cannot be worked out cannot, by setting.
    pub faults: Vec<(String, String)>,
    /// What they may read.
    pub help: FormulaHelp,
    /// What the setting at a place, as the thing's file has it, measures,
    /// where it may keep a formula ([`formula_setting`]).
    pub keeps: Keeping,
    /// Millimetres in the job's unit, which a bare number in a formula of a
    /// length or a feed is in.
    pub unit: f64,
}

/// The formulas of `thing`, which is `of` in `doc`, their values shown in `m`.
pub fn of<T: Keeps + Clone + 'static>(
    doc: &Document,
    of: &ExpressionOf,
    thing: &T,
    m: Measure,
) -> Formulas {
    let snapshot = thing.clone();
    Formulas {
        faults: doc.faults_of(of),
        help: help(&doc.job, T::SCOPE, m),
        keeps: Rc::new(move |path| formula_setting(&snapshot, path)),
        unit: doc.job.unit.millimetres(),
    }
}

/// What a formula of a `scope` in `job` may read, values shown in `m`.
pub fn help(job: &Job, scope: Scope, m: Measure) -> FormulaHelp {
    let values = job.variable_values();
    let mut names: Vec<(String, String)> = values
        .iter()
        .map(|(name, v)| {
            let shown = match v {
                Ok(a) => amount_text(*a, m),
                Err(_) => "cannot be worked out".into(),
            };
            (name.clone(), format!("a variable, {shown}"))
        })
        .collect();
    for (name, what) in EXPRESSION_NAMES {
        if scope == Scope::Operation || name == "tolerance" {
            names.push((name.to_string(), what.to_string()));
        }
    }
    FormulaHelp {
        names,
        unit: bare_unit(job.unit),
    }
}

/// What a bare number in a formula of a job in `unit` is.
pub fn bare_unit(unit: LengthUnit) -> String {
    match unit {
        LengthUnit::Mm => "millimetres, the job's unit".into(),
        LengthUnit::Inch => "inches, the job's unit".into(),
    }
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
        let h = help(&job, Scope::Stock, Measure::Metric);
        assert_eq!(h.names[0].0, "stock_height");
        assert!(h.names[0].1.contains("1.5"));
        assert!(h.names.iter().any(|(n, _)| n == "tolerance"));
        assert!(!h.names.iter().any(|(n, _)| n == "tool_diameter"));
        let op = help(&job, Scope::Operation, Measure::Metric);
        assert!(op.names.iter().any(|(n, _)| n == "tool_diameter"));
        assert_eq!(h.unit, "millimetres, the job's unit");
    }
}
