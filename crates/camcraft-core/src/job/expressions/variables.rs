//! The job's variables: names a person gives numbers or formulas, read by
//! name in any formula of the job's (`stock_height`, `(stock_height - 1.2) /
//! 2`). A variable belongs to no operation, so its formula reads other
//! variables and the job's tolerance, never a tool or an operation's
//! settings. They are worked out first, in the order their reading of each
//! other needs.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{NAMES, Names, is_name};
use crate::job::Job;
use crate::job::expr::{self, Amount, Expr};

/// What a variable is, as the job file gives it: a number, or a formula.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Variable {
    /// A number, bare: in the job's unit where it meets a length or is put
    /// into one.
    Number(f64),
    /// A formula, worked out.
    Formula(String),
}

/// What each variable comes to, by name, or why it cannot be worked out.
pub type VariableValues = BTreeMap<String, Result<Amount, String>>;

/// Why `name` cannot be a variable's, or `None` where it can: a letter or
/// `_` first, then letters, digits and `_`; and not one of the names an
/// operation's formula reads ([`NAMES`]), a word of the language (`true`,
/// `false`, `PI`, `Math`) or a unit (`mm`, `cm`, `m`, `in`, `ft`), which a
/// formula would read as that.
pub fn variable_name_fault(name: &str) -> Option<String> {
    let mut chars = name.chars();
    let first_ok = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    if !first_ok || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Some(format!(
            "'{name}' cannot be a variable's name: it must start with a letter or _, and have \
             only letters, digits and _"
        ));
    }
    if is_name(name) {
        return Some(format!(
            "'{name}' cannot be a variable's name: an operation's formula reads it as {}",
            NAMES
                .iter()
                .find(|(n, _)| *n == name)
                .map_or("", |(_, what)| what)
        ));
    }
    if expr::is_reserved(name) {
        return Some(format!(
            "'{name}' cannot be a variable's name: a formula reads it as a word of its own"
        ));
    }
    None
}

impl Job {
    /// What each of the job's variables comes to, or why it cannot be worked
    /// out: worked out in the order their reading of each other needs, a
    /// number as it is, bare. A variable whose name cannot be one, whose
    /// formula cannot be read or worked out, which reads one that cannot,
    /// which reads a tool's or an operation's value, or which reads itself
    /// by way of others (a loop: each in it says which they are) cannot be.
    pub fn variable_values(&self) -> VariableValues {
        let mut values = VariableValues::new();
        // Those still to work out, with the variables each reads.
        let mut waiting: BTreeMap<&str, (Expr, BTreeSet<&str>)> = BTreeMap::new();
        for (name, v) in &self.variables {
            if let Some(why) = variable_name_fault(name) {
                values.insert(name.clone(), Err(why));
                continue;
            }
            match v {
                Variable::Number(n) if n.is_finite() => {
                    values.insert(name.clone(), Ok(Amount::plain(*n)));
                }
                Variable::Number(_) => {
                    values.insert(name.clone(), Err("it is no finite number".into()));
                }
                Variable::Formula(text) => match Expr::parse(text) {
                    Ok(e) => {
                        let reads = e
                            .names()
                            .into_iter()
                            .filter_map(|(n, _)| {
                                self.variables.get_key_value(n).map(|(k, _)| k.as_str())
                            })
                            .collect();
                        waiting.insert(name, (e, reads));
                    }
                    Err(e) => {
                        values.insert(name.clone(), Err(e.to_string()));
                    }
                },
            }
        }
        loop {
            // Each whose variables are all worked out, or cannot be.
            let ready: Vec<&str> = waiting
                .iter()
                .filter(|(_, (_, reads))| reads.iter().all(|r| values.contains_key(*r)))
                .map(|(name, _)| *name)
                .collect();
            if ready.is_empty() {
                // What is left reads itself, or reads what does: those in a
                // loop say so, and the rest are worked out next turn.
                let Some(path) = waiting.keys().find_map(|n| loop_through(n, &waiting)) else {
                    break;
                };
                for member in &path {
                    let shown: Vec<String> = path.iter().map(|n| format!("`{n}`")).collect();
                    values.insert(
                        (*member).to_string(),
                        Err(format!(
                            "it reads itself, in a loop: {}, each reading the next, and the \
                             last the first",
                            shown.join(", ")
                        )),
                    );
                }
                for member in path {
                    waiting.remove(member);
                }
                continue;
            }
            for name in ready {
                let Some((expr, _)) = waiting.remove(name) else {
                    continue;
                };
                let names = Names {
                    variables: &values,
                    tolerance: self.tolerance,
                    unit: self.unit.millimetres(),
                    tool: None,
                };
                let value = names.variable(&expr);
                values.insert(name.to_string(), value);
            }
        }
        values
    }
}

/// The variables of a loop `name` is in, from it round to the last before
/// it again, among those `waiting`; `None` where it is in none.
fn loop_through<'a>(
    name: &'a str,
    waiting: &BTreeMap<&'a str, (Expr, BTreeSet<&'a str>)>,
) -> Option<Vec<&'a str>> {
    // Breadth first from what it reads, each reached by the way it was
    // first, so the loop found is a shortest.
    let mut came_from: BTreeMap<&str, &str> = BTreeMap::new();
    let mut next: Vec<&str> = vec![name];
    while !next.is_empty() {
        let mut after = Vec::new();
        for n in next {
            let Some((_, reads)) = waiting.get(n) else {
                continue;
            };
            for r in reads {
                if *r == name {
                    let mut path = vec![n];
                    let mut at = n;
                    while at != name {
                        at = *came_from.get(at)?;
                        path.push(at);
                    }
                    path.reverse();
                    return Some(path);
                }
                if !came_from.contains_key(r) && waiting.contains_key(r) {
                    came_from.insert(r, n);
                    after.push(*r);
                }
            }
        }
        next = after;
    }
    None
}

impl Names<'_> {
    /// What a variable's formula `expr` comes to, reading the variables
    /// worked out so far and the tolerance.
    fn variable(&self, expr: &Expr) -> Result<Amount, String> {
        for (name, _) in expr.names() {
            if is_name(name) && name != "tolerance" {
                return Err(format!(
                    "`{name}` is an operation's: a variable belongs to no operation, so it \
                     cannot read it"
                ));
            }
            if let Some(Err(why)) = self.variables.get(name) {
                return Err(format!(
                    "it reads `{name}`, which cannot be worked out: {why}"
                ));
            }
        }
        let read = |name: &str| match self.variables.get(name) {
            Some(Ok(a)) => Some(expr::Value::Number(*a)),
            _ => (name == "tolerance").then(|| expr::Value::length(self.tolerance)),
        };
        expr.amount(&read, self.unit).map_err(|e| e.to_string())
    }
}
