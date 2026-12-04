//! The job's variables, as the tree and their panel edit them: added,
//! given a number or a formula, renamed with every formula that reads them,
//! and deleted, asking first where formulas read them ([decision 0078]).
//!
//! [decision 0078]: ../../../../docs/decisions/0078-variables-and-the-jobs-unit.md

use camcraft_core::job::expr::Expr;
use camcraft_core::job::{ExpressionOf, LengthUnit, Variable, variable_name_fault};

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
/// is one, a formula otherwise.
pub fn variable_of(text: &str) -> Variable {
    let text = text.trim().replace('\u{2212}', "-");
    match text.parse::<f64>() {
        Ok(n) if n.is_finite() => Variable::Number(n),
        _ => Variable::Formula(text),
    }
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
        self.selection = Selection::Variable(name.clone());
        name
    }

    /// Give variable `name` the number or formula `text` is.
    pub fn set_variable(&mut self, name: &str, text: &str) {
        if let Some(v) = self.job.variables.get_mut(name) {
            *v = variable_of(text);
        }
    }

    /// Rename variable `from` to `to`, and every formula that reads it with it
    /// ([`camcraft_core::job::Job::rename_variable`]); one selected stays
    /// selected. Why not, where it cannot be.
    pub fn rename_variable(&mut self, from: &str, to: &str) -> Result<(), String> {
        let to = to.trim();
        self.job.rename_variable(from, to)?;
        if self.selection == Selection::Variable(from.to_string()) {
            self.selection = Selection::Variable(to.to_string());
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
            .map(|(of, setting)| {
                let whose = self.whose(&of);
                if setting.is_empty() {
                    whose
                } else {
                    format!("{whose}, {setting}")
                }
            })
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
            self.selection = Selection::Variables;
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

    /// Say in the log how many of the job's formulas have a bare number,
    /// which now means the job's unit: after the unit is changed.
    pub fn say_unit_changed(&mut self) {
        let bare = self
            .job
            .formulas()
            .iter()
            .filter(|(_, _, text)| Expr::parse(text).is_ok_and(|e| e.has_bare_numbers()))
            .count();
        let unit = match self.job.unit {
            LengthUnit::Mm => "millimetres",
            LengthUnit::Inch => "inches",
        };
        let variables = self
            .job
            .variables
            .values()
            .filter(|v| matches!(v, Variable::Number(_)))
            .count();
        let n = bare + variables;
        if n > 0 {
            let s = if n == 1 { "" } else { "s" };
            self.note(
                Level::Info,
                format!(
                    "the job's unit is now {unit}: {n} number{s} without a unit in its \
                     formulas and variables now mean {unit}"
                ),
            );
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp,
    clippy::panic
)]
mod tests;
