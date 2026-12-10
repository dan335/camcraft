//! The job's variables, as the tree and their panel edit them: added,
//! given a number or a formula, renamed with every formula that reads them,
//! and deleted, asking first where formulas read them ([decision 0078]).
//!
//! [decision 0078]: ../../../../docs/decisions/0078-variables-and-the-jobs-unit.md

use camcraft_core::job::expr::Amount;
use camcraft_core::job::{ExpressionOf, Job, LengthUnit, Variable, variable_name_fault};

use super::{Document, Level, Selection};

/// A question the document waits on an answer to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asking {
    /// Delete variable `name`, which these formulas read, each said as
    /// "stock 'blank', size.2"?
    DeleteVariable {
        /// The variable.
        name: String,
        /// What reads it.
        readers: Vec<String>,
    },
}

/// What `text`, typed as a variable's number or formula, is: a number where it
/// is one or plain arithmetic, a formula otherwise.
pub fn variable_of(text: &str) -> Variable {
    crate::ui::field::formula::variable_of(text)
}

/// A variable's number or formula as it is typed.
pub fn variable_text(v: &Variable) -> String {
    match v {
        Variable::Number(n) => n.to_string(),
        Variable::Formula(text) => text.clone(),
    }
}

impl Document {
    /// Add a variable at nought, under a name no variable has, and select it.
    /// Its name.
    pub fn add_variable(&mut self) -> String {
        let name = (1..)
            .map(|k| format!("variable_{k}"))
            .find(|n| !self.job.variables.contains_key(n))
            .unwrap_or_default();
        self.job
            .variables
            .insert(name.clone(), Variable::Number(0.0));
        self.select(Selection::Variable(name.clone()));
        name
    }

    /// Give variable `name` the number or formula `text` is.
    pub fn set_variable(&mut self, name: &str, text: &str) {
        if let Some(v) = self.job.variables.get_mut(name) {
            *v = variable_of(text);
        }
    }

    /// What `text`, as variable `name`'s value, would come to, the job's other
    /// variables as they are; why not, where it cannot be worked out.
    pub fn try_variable(&self, name: &str, text: &str) -> Result<Amount, String> {
        let mut trial = Job {
            unit: self.job.unit,
            tolerance: self.job.tolerance,
            variables: self.job.variables.clone(),
            ..Job::default()
        };
        trial.variables.insert(name.to_string(), variable_of(text));
        trial
            .variable_values()
            .remove(name)
            .unwrap_or_else(|| Err("it cannot be worked out".into()))
    }

    /// Rename variable `from` to `to`, and every formula that reads it with it
    /// ([`camcraft_core::job::Job::rename_variable`]); one selected stays
    /// selected. Why not, where it cannot be.
    pub fn rename_variable(&mut self, from: &str, to: &str) -> Result<(), String> {
        let to = to.trim();
        self.job.rename_variable(from, to)?;
        if self.selection == Selection::Variable(from.to_string()) {
            self.select(Selection::Variable(to.to_string()));
        }
        Ok(())
    }

    /// Each formula that reads variable `name`, said as whose it is and the
    /// setting: "stock 'blank', size.2", "operation 'rough' of setup 'top',
    /// passes.stepdown", "variable 'depth'".
    pub fn readers_of_variable(&self, name: &str) -> Vec<String> {
        self.job
            .readers_of(name)
            .into_iter()
            .map(|(of, setting)| self.named(&of, &setting))
            .collect()
    }

    /// Who keeps a formula, as a person names it: "operation 'rough' of setup
    /// 'top'" rather than by its place.
    pub fn whose(&self, of: &ExpressionOf) -> String {
        match of {
            ExpressionOf::Operation { setup, index } => {
                let op = self
                    .setup(setup)
                    .and_then(|s| s.operations.get(*index))
                    .map_or_else(|| format!("{}", index + 1), |o| o.name.clone());
                format!("operation '{op}' of setup '{setup}'")
            }
            other => other.to_string(),
        }
    }

    /// Delete variable `name`, asking first where formulas read it
    /// ([`Document::asking`]): those then cannot be worked out, and keep the
    /// numbers they last came to.
    pub fn ask_delete_variable(&mut self, name: &str) {
        let readers = self.readers_of_variable(name);
        if readers.is_empty() {
            self.delete_variable(name);
        } else {
            self.asking = Some(Asking::DeleteVariable {
                name: name.to_string(),
                readers,
            });
        }
    }

    /// Delete variable `name`: formulas that read it then cannot be worked
    /// out, and say so. One selected leaves the variables selected.
    pub fn delete_variable(&mut self, name: &str) {
        if self.job.variables.remove(name).is_none() {
            return;
        }
        if self.selection == Selection::Variable(name.to_string()) {
            self.select(Selection::Variables);
        }
    }

    /// Why `to` cannot be variable `from`'s name, where it cannot: as
    /// [`variable_name_fault`], or another variable has it.
    pub fn variable_name_fault(&self, from: &str, to: &str) -> Option<String> {
        let to = to.trim();
        if to == from {
            return None;
        }
        variable_name_fault(to).or_else(|| {
            self.job
                .variables
                .contains_key(to)
                .then(|| format!("there is a variable '{to}' already"))
        })
    }

    /// Change the job's unit to `to`, every formula coming to what it did
    /// ([`camcraft_core::job::Job::change_unit`]), and say in the log what was
    /// written again: how many formulas and variables now carry their unit,
    /// with one of them. Where a formula would not come to the same, nothing
    /// changes, and each such formula is the error.
    pub fn change_unit(&mut self, to: LengthUnit) -> Result<(), Vec<UnitRefused>> {
        let change = self.job.change_unit(to);
        if !change.made() {
            return Err(change
                .unkept
                .iter()
                .map(|u| {
                    let would = match &u.would_be {
                        Ok(a) => format!("would come to {a}"),
                        Err(why) => format!("could not be worked out ({why})"),
                    };
                    UnitRefused {
                        of: u.of.clone(),
                        setting: u.setting.clone(),
                        formula: u.before.clone(),
                        line: format!(
                            "{}: `{}` written `{}` came to {} and {would}",
                            self.named(&u.of, &u.setting),
                            u.before,
                            u.after,
                            u.was
                        ),
                    }
                })
                .collect());
        }
        // A formula's, where one was written, as the example.
        let Some(first) = change
            .rewritten
            .iter()
            .find(|r| !matches!(r.of, ExpressionOf::Variable(_)))
            .or(change.rewritten.first())
        else {
            return Ok(());
        };
        let variables = change
            .rewritten
            .iter()
            .filter(|r| matches!(r.of, ExpressionOf::Variable(_)))
            .count();
        let formulas = change.rewritten.len() - variables;
        let count = |n: usize, what: &str| match n {
            0 => None,
            1 => Some(format!("1 {what}")),
            n => Some(format!("{n} {what}s")),
        };
        let counted: Vec<String> = [count(formulas, "formula"), count(variables, "variable")]
            .into_iter()
            .flatten()
            .collect();
        let unit = match to {
            LengthUnit::Mm => "millimetres",
            LengthUnit::Inch => "inches",
        };
        let carry = match change.rewritten.len() {
            1 => "now carries its unit, so it comes",
            _ => "now carry their unit, so each comes",
        };
        self.note(
            Level::Info,
            format!(
                "the job's unit is now {unit}: {} {carry} to what it did (`{}` is now `{}`)",
                counted.join(" and "),
                first.before,
                first.after
            ),
        );
        Ok(())
    }

    /// Whether the job still has the formula `r` names, as it was: one
    /// fixed or removed since, it has not.
    pub fn still_has(&self, r: &UnitRefused) -> bool {
        self.job
            .formulas()
            .iter()
            .any(|(of, setting, text)| *of == r.of && *setting == r.setting && *text == r.formula)
    }

    /// A formula's owner and setting, as a person names them: a variable by
    /// its name alone.
    fn named(&self, of: &ExpressionOf, setting: &str) -> String {
        let whose = self.whose(of);
        if setting.is_empty() {
            whose
        } else {
            format!("{whose}, {setting}")
        }
    }
}

/// A formula that kept the job's unit from being changed: it would not come
/// to what it did.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitRefused {
    /// Whose it is.
    pub of: ExpressionOf,
    /// Its setting; empty for a variable.
    pub setting: String,
    /// Its text, as it was.
    pub formula: String,
    /// What is said of it.
    pub line: String,
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp,
    clippy::panic
)]
mod tests;
