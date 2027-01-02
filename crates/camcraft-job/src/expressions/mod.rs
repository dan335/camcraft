//! Settings worked out from formulas. A stock, a model, a layout's part, a
//! setup and an operation each keep theirs in `expressions`, a setting named
//! by its place in the job file ([`super::settings`]) and the formula it is
//! worked out from ([`crate::expr`]). Any formula reads the job's
//! variables ([`Variable`]) and its tolerance by name; an operation's reads
//! its tool and its own settings too ([`Operation::expression_value`]). The
//! setting itself still holds the number, as a job file without formulas has
//! it, so everything that reads a job reads it as before.
//!
//! A bare number a formula comes to is put into a length or a feed in the
//! job's unit ([`Job::unit`]), and taken in it where it meets a length
//! ([`crate::expr::Expr::amount`]); what each setting measures is
//! [`super::quantity`]'s. In a job in millimetres every formula comes to what
//! it did before the job had a unit. Changing the job's unit
//! ([`Job::change_unit`]) writes the old unit into what was read in it, so
//! every formula comes to what it did.

mod unit;
mod variables;

use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;
use serde::de::DeserializeOwned;
use toml::{Table, Value as Toml};

pub use unit::{Reading, Rewrite, UnitChange, Unkept};
pub use variables::{Variable, VariableValues, variable_name_fault};

use super::quantity::{self, Quantity, Scope};
use super::settings::{Number, at, number_kind, number_kind_uncached, put};
use super::{Job, LayoutPart, ModelDef, Operation, Setup, StockDef, StockSpec, ToolKind, ToolSpec};
use crate::expr::{Amount, Expr, Value};

/// Whose a formula is.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ExpressionOf {
    /// The job's variable, by name.
    Variable(String),
    /// A model, by name: its box, its body.
    Model(String),
    /// A part of a layout: where it stands, its copies.
    Part {
        /// Its layout, by name.
        layout: String,
        /// Its place in the layout's list, from zero: a model may be a part
        /// of one layout more than once.
        index: usize,
        /// Its model, by name.
        model: String,
    },
    /// A stock of a layout.
    Stock {
        /// Its layout, by name.
        layout: String,
        /// The stock, by name.
        stock: String,
    },
    /// A setup, by name: its own settings, its work zero.
    Setup(String),
    /// An operation, by its setup's name and its place in it, from zero.
    Operation {
        /// Its setup, by name.
        setup: String,
        /// Its place in the setup, from zero.
        index: usize,
    },
}

impl fmt::Display for ExpressionOf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Variable(n) => write!(f, "variable '{n}'"),
            Self::Model(n) => write!(f, "model '{n}'"),
            Self::Part { layout, model, .. } => {
                write!(f, "model '{model}' of layout '{layout}'")
            }
            Self::Stock { layout, stock } => write!(f, "stock '{stock}' of layout '{layout}'"),
            Self::Setup(n) => write!(f, "setup '{n}'"),
            Self::Operation { setup, index } => {
                write!(f, "operation {} of setup '{setup}'", index + 1)
            }
        }
    }
}

/// A formula that could not be worked out, or not put where it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpressionFault {
    /// Whose it is.
    pub of: ExpressionOf,
    /// The setting it is for, by its place (`passes.stepover`); empty for a
    /// variable, which is its formula.
    pub setting: String,
    /// Why.
    pub message: String,
}

/// How many times a thing's formulas are worked out in turn, at most, so one
/// that reads a setting another sets reads it set: as deep as anyone chains
/// them, and never forever when two read each other.
const ROUNDS: usize = 8;

/// Every name an operation's formula may read beside the job's variables,
/// and what it is, as the panels list them. Of these, a variable's formula
/// and a stock's, a model's or a setup's read only `tolerance`.
pub const NAMES: [(&str, &str); 21] = [
    ("tool_diameter", "the tool's diameter"),
    ("tool_cornerRadius", "the tool's corner radius"),
    (
        "tool_fluteLength",
        "the tool's flute length, two diameters if it gives none",
    ),
    ("tool_shoulderLength", "the tool's shoulder length"),
    ("tool_shaftDiameter", "the tool's shank diameter"),
    ("tool_overallLength", "the tool's overall length"),
    (
        "tool_taperAngle",
        "a cone's taper from its axis: half its included angle",
    ),
    ("tool_numberOfFlutes", "how many flutes the tool has"),
    ("tool_threadPitch", "a thread mill's pitch"),
    (
        "tool_threadProfileAngle",
        "a thread mill's tooth's profile angle, 60 if it gives none",
    ),
    (
        "tool_type",
        "'flat end mill', 'ball end mill', 'bull nose end mill', 'chamfer mill', 'drill' or \
         'thread mill'",
    ),
    ("tool_spindleSpeed", "the spindle speed, in rev/min"),
    ("tool_feedCutting", "the cutting feed"),
    ("tool_feedPlunge", "the plunge feed"),
    ("tolerance", "the job's tolerance"),
    ("stepover", "the stepover"),
    ("optimalLoad", "adaptive's width of cut, its stepover"),
    ("maximumStepdown", "the stepdown"),
    ("stockToLeave", "the stock left on walls"),
    ("axialStockToLeave", "the stock left on floors"),
    ("safeDistance", "the rapid clearance"),
];

/// Item `gone` of the list `list` taken out of what `expressions` are of:
/// its settings' formulas go with it, and those of each item after it are of
/// one place earlier (`surfaces.group.2.radial` of `surfaces.group.1`).
pub(crate) fn taken_out(expressions: &mut BTreeMap<String, String>, list: &str, gone: usize) {
    let place = |path: &str| -> Option<(usize, String)> {
        let rest = path.strip_prefix(list)?.strip_prefix('.')?;
        let (k, setting) = rest.split_once('.')?;
        Some((k.parse().ok()?, setting.to_string()))
    };
    *expressions = std::mem::take(expressions)
        .into_iter()
        .filter_map(|(path, text)| match place(&path) {
            Some((k, _)) if k == gone => None,
            Some((k, setting)) if k > gone => Some((format!("{list}.{}.{setting}", k - 1), text)),
            _ => Some((path, text)),
        })
        .collect();
}

/// Whether `name` is one of [`NAMES`].
fn is_name(name: &str) -> bool {
    NAMES.iter().any(|(n, _)| *n == name)
}

/// The power of length each of [`NAMES`] reads as, with a tool or without
/// ([`Operation::expression_value`]): 1 for a length or a feed, 0 for a
/// speed, an angle or a count; `None` for the tool's type, which is text,
/// and for any other name.
fn name_power(name: &str) -> Option<i32> {
    match name {
        "tool_taperAngle"
        | "tool_numberOfFlutes"
        | "tool_threadProfileAngle"
        | "tool_spindleSpeed" => Some(0),
        "tool_type" => None,
        _ => is_name(name).then_some(1),
    }
}

impl Operation {
    /// What `name` reads in one of this operation's formulas, with `tool`
    /// its tool and `tolerance` the job's, by the names in [`NAMES`]: a size,
    /// a feed or a setting that is a length is a length, in millimetres (a
    /// feed in mm/min); a speed, an angle or a count is a bare number. `None`
    /// for a name with no such value, as a tool's overall length it does not
    /// give.
    pub fn expression_value(
        &self,
        name: &str,
        tool: Option<&ToolSpec>,
        tolerance: f64,
    ) -> Option<Value> {
        let mm = Value::length;
        let n = Value::plain;
        Some(match name {
            "tolerance" => mm(tolerance),
            "stepover" | "optimalLoad" => mm(self.passes.stepover),
            "maximumStepdown" => mm(self.passes.stepdown?),
            "stockToLeave" => mm(self.passes.stock_to_leave.radial),
            "axialStockToLeave" => mm(self.passes.stock_to_leave.axial),
            "safeDistance" => mm(self.linking.safe_distance),
            "tool_feedCutting" => mm(self.passes.feed),
            "tool_feedPlunge" => mm(self.linking.plunge_feed),
            "tool_spindleSpeed" => n(f64::from(self.passes.rpm.or(tool.map(|t| t.rpm))?)),
            _ => {
                let t = tool?;
                match name {
                    "tool_diameter" => mm(t.diameter),
                    "tool_cornerRadius" => mm(t.corner_radius()),
                    "tool_fluteLength" => mm(t.flute_length()),
                    "tool_shoulderLength" => mm(t.shoulder_length?),
                    "tool_shaftDiameter" => mm(t.shank_diameter.unwrap_or(t.diameter)),
                    "tool_overallLength" => mm(t.overall_length?),
                    // A taper is measured from the axis.
                    "tool_taperAngle" => n(t.angle? / 2.0),
                    "tool_numberOfFlutes" => n(f64::from(t.flutes?)),
                    // A thread mill's alone.
                    "tool_threadPitch" if t.kind == ToolKind::ThreadMill => mm(t.pitch?),
                    "tool_threadProfileAngle" if t.kind == ToolKind::ThreadMill => {
                        n(t.thread_profile())
                    }
                    "tool_type" => Value::Text(t.kind.type_name().into()),
                    _ => return None,
                }
            }
        })
    }

    /// Work out each of its formulas, with `tool` its tool and `tolerance`
    /// the job's, in a job in millimetres with no variables, and put what
    /// each comes to in its setting: a whole number where the setting is one.
    /// In turns until nothing changes, so one that reads a setting another
    /// sets (a ramp feed the plunge feed) reads it set. Those that cannot be
    /// leave their settings as they were, and say why; those that read the
    /// tool, with none, wait for one. [`Job::work_out_operation`] works one
    /// out in its job.
    pub fn work_out_expressions(&mut self, tool: Option<&ToolSpec>, tolerance: f64) -> Worked {
        let none = VariableValues::new();
        work_out(
            self,
            &Names {
                variables: &none,
                tolerance,
                unit: 1.0,
                tool,
            },
        )
    }
}

/// What working out a thing's formulas did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Worked {
    /// Whether any setting changed.
    pub changed: bool,
    /// Those that could not be worked out, by setting, with why.
    pub faults: Vec<(String, String)>,
}

/// What a formula is worked out with.
struct Names<'a> {
    /// The job's variables, worked out.
    variables: &'a VariableValues,
    /// The job's tolerance.
    tolerance: f64,
    /// Millimetres in the job's unit.
    unit: f64,
    /// An operation's tool, if it has one.
    tool: Option<&'a ToolSpec>,
}

impl Names<'_> {
    /// What `text`, one of `thing`'s formulas, comes to: `None` where it
    /// reads the tool and there is none yet, so it waits for one.
    fn amount<T: Keeps>(&self, thing: &T, text: &str) -> Result<Option<Amount>, String> {
        let expr = Expr::parse(text).map_err(|e| e.to_string())?;
        for (name, _) in expr.names() {
            if T::SCOPE == Scope::Operation {
                if self.tool.is_none()
                    && name.starts_with("tool_")
                    && is_name(name)
                    && thing.own(name, None, self.tolerance).is_none()
                {
                    return Ok(None);
                }
            } else if is_name(name) && name != "tolerance" {
                return Err(format!(
                    "`{name}` is an operation's: {} formula cannot read it",
                    scope_name(T::SCOPE)
                ));
            }
            if let Some(Err(why)) = self.variables.get(name) {
                return Err(format!(
                    "it reads `{name}`, which cannot be worked out: {why}"
                ));
            }
        }
        let read = |name: &str| self.value(thing, name);
        expr.amount(&read, self.unit)
            .map(Some)
            .map_err(|e| e.to_string())
    }

    /// What `name` reads in one of `thing`'s formulas.
    fn value<T: Keeps>(&self, thing: &T, name: &str) -> Option<Value> {
        thing
            .own(name, self.tool, self.tolerance)
            .or_else(|| match self.variables.get(name) {
                Some(Ok(a)) => Some(Value::Number(*a)),
                _ => None,
            })
            .or_else(|| (name == "tolerance").then(|| Value::length(self.tolerance)))
    }
}

/// What a formula is worked out with in a job, held apart from it
/// ([`Job::trial`]): its variables worked out, its tolerance, its unit, and
/// an operation's tool. For a person's formula to be tried as it is typed,
/// and before it is kept.
#[derive(Debug, Clone, PartialEq)]
pub struct Trial {
    variables: VariableValues,
    tolerance: f64,
    /// Millimetres in the job's unit.
    unit: f64,
    tool: Option<ToolSpec>,
}

impl Trial {
    /// What each of the job's variables comes to, or why it cannot be.
    pub fn variables(&self) -> &VariableValues {
        &self.variables
    }

    /// What `name` reads in one of `thing`'s formulas now: its own setting
    /// or its tool's, a variable, the tolerance; `None` for a name it has
    /// no value for.
    pub fn value<T: Keeps>(&self, thing: &T, name: &str) -> Option<Value> {
        Names {
            variables: &self.variables,
            tolerance: self.tolerance,
            unit: self.unit,
            tool: self.tool.as_ref(),
        }
        .value(thing, name)
    }

    /// What `text`, kept as `thing`'s formula for the setting at `setting`,
    /// would put there as the job works its formulas out: the number the
    /// setting would hold (a whole number where it holds one), `None` where
    /// it reads the tool and there is none yet, or why it cannot be worked
    /// out. Nothing is changed.
    pub fn formula<T: Keeps>(
        &self,
        thing: &T,
        setting: &str,
        text: &str,
    ) -> Result<Option<f64>, String> {
        let names = Names {
            variables: &self.variables,
            tolerance: self.tolerance,
            unit: self.unit,
            tool: self.tool.as_ref(),
        };
        let Some(amount) = names.amount(thing, text)? else {
            return Ok(None);
        };
        let table = thing
            .table()
            .ok_or_else(|| "it cannot be read as its file has it".to_string())?;
        let (q, number) = setting_kind(thing, &table, setting)
            .ok_or_else(|| "there is no number setting there".to_string())?;
        match put_as(amount, q, number, self.unit)? {
            Toml::Float(v) => Ok(Some(v)),
            #[allow(clippy::cast_precision_loss)]
            Toml::Integer(v) => Ok(Some(v as f64)),
            _ => Err("it comes to no number".into()),
        }
    }
}

/// What a person calls a formula of a `scope`, as "a stock's".
fn scope_name(scope: Scope) -> &'static str {
    match scope {
        Scope::Model => "a model's",
        Scope::Part => "a laid model's",
        Scope::Stock => "a stock's",
        Scope::Setup => "a setup's",
        Scope::Operation => "an operation's",
    }
}

/// What the setting at `path` of `thing` measures, where it is a number
/// setting `thing` may keep a formula for as it is now: `None` where it may
/// not, as a material's, a sheet's turn by a step where it turns by quarter
/// turns, or no setting at all. What a form asks of a field before it keeps
/// a formula typed into it.
pub fn formula_setting<T: Keeps>(thing: &T, path: &str) -> Option<Quantity> {
    let q = quantity::of(T::SCOPE, path)?;
    let table = thing.table()?;
    match thing.variant() {
        Some(variant) => number_kind::<T>(&table, path, variant),
        None => number_kind_uncached::<T>(&table, path),
    }?;
    Some(q)
}

/// A kind of thing that keeps formulas for its settings: a model, a stock,
/// a setup and an operation.
pub trait Keeps: Serialize + DeserializeOwned + PartialEq {
    /// Which kind of thing it is.
    const SCOPE: Scope;

    /// Its formulas, by setting.
    fn formulas(&self) -> &BTreeMap<String, String>;

    /// What decides which settings it has, the same for every one of its
    /// kind that has it, so what each setting holds is found once: an
    /// operation's strategy. `None` where it is not one thing alone, as a
    /// stock's settings follow how each of its sides is placed: found each
    /// time.
    fn variant(&self) -> Option<&str> {
        None
    }

    /// What `name` reads of its own, `tool` its tool: an operation's sizes,
    /// feeds and settings.
    fn own(&self, _name: &str, _tool: Option<&ToolSpec>, _tolerance: f64) -> Option<Value> {
        None
    }

    /// It as its file has it, with each part a formula may set a place in
    /// written where its file leaves it out at its default: a list cannot be
    /// set a place at a time where it is not there.
    fn table(&self) -> Option<Table> {
        Table::try_from(self).ok()
    }
}

impl Keeps for Operation {
    const SCOPE: Scope = Scope::Operation;

    fn formulas(&self) -> &BTreeMap<String, String> {
        &self.expressions
    }

    fn variant(&self) -> Option<&str> {
        Some(self.strategy.name())
    }

    fn own(&self, name: &str, tool: Option<&ToolSpec>, tolerance: f64) -> Option<Value> {
        self.expression_value(name, tool, tolerance)
    }
}

impl Keeps for ModelDef {
    const SCOPE: Scope = Scope::Model;

    fn formulas(&self) -> &BTreeMap<String, String> {
        &self.expressions
    }

    fn table(&self) -> Option<Table> {
        let mut t = Table::try_from(self).ok()?;
        // Left out as drawn, they are there for a formula to set.
        if !t.contains_key("rotation") {
            t.insert("rotation".into(), Toml::try_from(self.rotation).ok()?);
        }
        if !t.contains_key("scale") {
            t.insert("scale".into(), Toml::Float(self.scale));
        }
        Some(t)
    }
}

impl Keeps for LayoutPart {
    const SCOPE: Scope = Scope::Part;

    fn formulas(&self) -> &BTreeMap<String, String> {
        &self.expressions
    }

    fn table(&self) -> Option<Table> {
        let mut t = Table::try_from(self).ok()?;
        if !t.contains_key("transform") {
            t.insert(
                "transform".into(),
                Toml::Table(Table::try_from(self.transform).ok()?),
            );
        }
        if self.sheet.is_some() && !t.contains_key("copies") {
            t.insert("copies".into(), Toml::Integer(i64::from(self.copies)));
        }
        // Left out as one copy, it is there for a formula to set, off a
        // sheet.
        if self.sheet.is_none() && !t.contains_key("repeat") {
            t.insert(
                "repeat".into(),
                Toml::Table(Table::try_from(self.repeat).ok()?),
            );
        }
        Some(t)
    }
}

impl Keeps for StockDef {
    const SCOPE: Scope = Scope::Stock;

    fn formulas(&self) -> &BTreeMap<String, String> {
        &self.expressions
    }

    fn table(&self) -> Option<Table> {
        let mut t = Table::try_from(self).ok()?;
        if let StockSpec::Arranged(a) = &self.spec
            && !t.contains_key("corner")
        {
            t.insert("corner".into(), Toml::try_from(a.corner).ok()?);
        }
        Some(t)
    }
}

impl Keeps for Setup {
    const SCOPE: Scope = Scope::Setup;

    fn formulas(&self) -> &BTreeMap<String, String> {
        &self.expressions
    }

    fn table(&self) -> Option<Table> {
        let mut t = Table::try_from(self).ok()?;
        let origin = t
            .entry("origin")
            .or_insert(Toml::Table(Table::try_from(&self.origin).ok()?));
        if let Some(o) = origin.as_table_mut()
            && !o.contains_key("offset")
        {
            o.insert("offset".into(), Toml::try_from(self.origin.offset()).ok()?);
        }
        Some(t)
    }
}

/// Work out each of `thing`'s formulas with `names`, in turns until nothing
/// changes ([`Operation::work_out_expressions`]).
fn work_out<T: Keeps>(thing: &mut T, names: &Names<'_>) -> Worked {
    let mut worked = Worked::default();
    for _ in 0..ROUNDS {
        let turn = work_out_once(thing, names);
        worked.faults = turn.faults;
        worked.changed |= turn.changed;
        if !turn.changed {
            break;
        }
    }
    worked
}

/// One turn of [`work_out`]: each formula reading the settings as they were
/// before any was worked out.
fn work_out_once<T: Keeps>(thing: &mut T, names: &Names<'_>) -> Worked {
    let mut worked = Worked::default();
    if thing.formulas().is_empty() {
        return worked;
    }
    let Some(mut table) = thing.table() else {
        return worked;
    };
    let faults = &mut worked.faults;
    let mut wrote = false;
    for (setting, text) in thing.formulas() {
        let amount = match names.amount(thing, text) {
            Ok(Some(a)) => a,
            // It reads the tool, and there is none yet: the setting keeps
            // its number until one is chosen.
            Ok(None) => continue,
            Err(e) => {
                faults.push((setting.clone(), e));
                continue;
            }
        };
        let Some((q, number)) = setting_kind(thing, &table, setting) else {
            faults.push((setting.clone(), "there is no number setting there".into()));
            continue;
        };
        let put_as = match put_as(amount, q, number, names.unit) {
            Ok(v) => v,
            Err(e) => {
                faults.push((setting.clone(), e));
                continue;
            }
        };
        if at(&table, setting) != Some(&put_as) {
            put(&mut table, setting, Some(put_as));
            wrote = true;
        }
    }
    if wrote {
        match Toml::Table(table).try_into::<T>() {
            Ok(new) => {
                worked.changed = new != *thing;
                *thing = new;
            }
            Err(e) => worked.faults.push((
                String::new(),
                format!("what they come to does not fit: {e}"),
            )),
        }
    }
    worked
}

/// What the setting at `setting` of `thing`, `table` it as its file has it,
/// measures and the kind of number it holds: `None` where it is no number
/// setting a formula may set.
fn setting_kind<T: Keeps>(thing: &T, table: &Table, setting: &str) -> Option<(Quantity, Number)> {
    let q = quantity::of(T::SCOPE, setting)?;
    let number = match thing.variant() {
        Some(variant) => number_kind::<T>(table, setting, variant),
        None => number_kind_uncached::<T>(table, setting),
    }?;
    Some((q, number))
}

/// What `amount` puts into a setting that measures `q` and holds a
/// `number`, in a job whose unit is `unit` millimetres; or why it cannot.
fn put_as(amount: Amount, q: Quantity, number: Number, unit: f64) -> Result<Toml, String> {
    // Clear of what arithmetic leaves past the ninth place, as 6.35 * 0.4
    // does: kept as it is written.
    let value = (amount.for_setting(q.measured(), unit)? * 1e9).round() / 1e9;
    match number {
        Number::Real => Ok(Toml::Float(value)),
        // A count or a speed, to the nearest.
        #[allow(clippy::cast_possible_truncation)]
        Number::Whole if value >= 0.0 => Ok(Toml::Integer(value.round() as i64)),
        Number::Whole => Err("it comes to less than zero".into()),
    }
}

/// Work out a setup's own formulas, its operations left aside: what they
/// set is the setup's, and its operations are worked out by themselves.
fn work_out_setup(setup: &mut Setup, names: &Names<'_>) -> Worked {
    if setup.expressions.is_empty() {
        return Worked::default();
    }
    let operations = std::mem::take(&mut setup.operations);
    let worked = work_out(setup, names);
    setup.operations = operations;
    worked
}

impl Job {
    /// Millimetres in the job's unit.
    fn mm_per_unit(&self) -> f64 {
        self.unit.millimetres()
    }

    /// Work out every formula into its setting: the variables first, in the
    /// order their reading of each other needs ([`Job::variable_values`]),
    /// then each model's, part's, stock's, setup's and operation's, each reading the
    /// variables, the tolerance and, an operation's, its own settings and its
    /// tool. Returns those that could not be.
    pub fn work_out_expressions(&mut self) -> Vec<ExpressionFault> {
        let values = self.variable_values();
        let mut faults: Vec<ExpressionFault> = values
            .iter()
            .filter_map(|(name, v)| {
                v.as_ref().err().map(|why| ExpressionFault {
                    of: ExpressionOf::Variable(name.clone()),
                    setting: String::new(),
                    message: why.clone(),
                })
            })
            .collect();
        let names = Names {
            variables: &values,
            tolerance: self.tolerance,
            unit: self.mm_per_unit(),
            tool: None,
        };
        let mut say =
            |of: &dyn Fn() -> ExpressionOf, worked: Worked| {
                faults.extend(worked.faults.into_iter().map(|(setting, message)| {
                    ExpressionFault {
                        of: of(),
                        setting,
                        message,
                    }
                }));
            };
        for m in &mut self.models {
            let worked = work_out(m, &names);
            say(&|| ExpressionOf::Model(m.name.clone()), worked);
        }
        for layout in &mut self.layouts {
            let name = &layout.name;
            for (index, part) in layout.parts.iter_mut().enumerate() {
                let worked = work_out(part, &names);
                say(
                    &|| ExpressionOf::Part {
                        layout: name.clone(),
                        index,
                        model: part.model.clone(),
                    },
                    worked,
                );
            }
            for s in &mut layout.stocks {
                let worked = work_out(s, &names);
                say(
                    &|| ExpressionOf::Stock {
                        layout: name.clone(),
                        stock: s.name.clone(),
                    },
                    worked,
                );
            }
        }
        for setup in &mut self.setups {
            let worked = work_out_setup(setup, &names);
            say(&|| ExpressionOf::Setup(setup.name.clone()), worked);
            for (index, op) in setup.operations.iter_mut().enumerate() {
                let tool = op.tool.as_ref().and_then(|t| self.tools.get(t));
                let worked = work_out(op, &Names { tool, ..names });
                say(
                    &|| ExpressionOf::Operation {
                        setup: setup.name.clone(),
                        index,
                    },
                    worked,
                );
            }
        }
        faults
    }

    /// Work out operation `op`'s formulas as though it were one of this
    /// job's: reading the job's variables, in its unit, with the tool of the
    /// job's it names. For an operation not yet in the job, as one made
    /// fresh to compare another with.
    pub fn work_out_operation(&self, op: &mut Operation) -> Worked {
        let values = self.variable_values();
        let names = Names {
            variables: &values,
            tolerance: self.tolerance,
            unit: self.mm_per_unit(),
            tool: self.tool_for(op),
        };
        work_out(op, &names)
    }

    /// What a formula of this job's is worked out with, held apart from it,
    /// `tool` an operation's tool: to try one before it is kept
    /// ([`Trial::formula`]).
    pub fn trial(&self, tool: Option<&ToolSpec>) -> Trial {
        Trial {
            variables: self.variable_values(),
            tolerance: self.tolerance,
            unit: self.mm_per_unit(),
            tool: tool.cloned(),
        }
    }

    /// Why each formula setup `index` is cut from cannot be worked out: its
    /// models', its layout's parts' and stocks', its own and those of its
    /// operations `runs`
    /// says run, worked out on copies, so the job is not changed. Each
    /// operation's by its place.
    pub fn setup_expression_faults(
        &self,
        index: usize,
        runs: &dyn Fn(usize) -> bool,
    ) -> Vec<ExpressionFault> {
        let Some(setup) = self.setups.get(index) else {
            return Vec::new();
        };
        let values = self.variable_values();
        let names = Names {
            variables: &values,
            tolerance: self.tolerance,
            unit: self.mm_per_unit(),
            tool: None,
        };
        let mut faults = Vec::new();
        let mut say =
            |of: ExpressionOf, worked: Worked| {
                faults.extend(worked.faults.into_iter().map(|(setting, message)| {
                    ExpressionFault {
                        of: of.clone(),
                        setting,
                        message,
                    }
                }));
            };
        for m in self.models_for(index) {
            if !m.expressions.is_empty() {
                say(
                    ExpressionOf::Model(m.name.clone()),
                    work_out(&mut m.clone(), &names),
                );
            }
        }
        for layout in setup.places.iter().filter_map(|p| self.layout(&p.layout)) {
            for (index, part) in layout
                .parts
                .iter()
                .enumerate()
                .filter(|(_, p)| !p.expressions.is_empty())
            {
                say(
                    ExpressionOf::Part {
                        layout: layout.name.clone(),
                        index,
                        model: part.model.clone(),
                    },
                    work_out(&mut part.clone(), &names),
                );
            }
            for s in layout.stocks.iter().filter(|s| !s.expressions.is_empty()) {
                say(
                    ExpressionOf::Stock {
                        layout: layout.name.clone(),
                        stock: s.name.clone(),
                    },
                    work_out(&mut s.clone(), &names),
                );
            }
        }
        if !setup.expressions.is_empty() {
            let mut own = Setup {
                operations: Vec::new(),
                ..setup.clone()
            };
            say(
                ExpressionOf::Setup(setup.name.clone()),
                work_out(&mut own, &names),
            );
        }
        for (i, op) in setup.operations.iter().enumerate() {
            if op.enabled && runs(i) && !op.expressions.is_empty() {
                let names = Names {
                    tool: self.tool_for(op),
                    ..names
                };
                say(
                    ExpressionOf::Operation {
                        setup: setup.name.clone(),
                        index: i,
                    },
                    work_out(&mut op.clone(), &names),
                );
            }
        }
        faults
    }

    /// Whether the job has variables, or anything has a formula: when there
    /// is nothing to work out, nor anything that could fail to be.
    pub fn has_expressions(&self) -> bool {
        !self.variables.is_empty()
            || self.models.iter().any(|m| !m.expressions.is_empty())
            || self.layouts.iter().any(|l| {
                l.parts.iter().any(|p| !p.expressions.is_empty())
                    || l.stocks.iter().any(|s| !s.expressions.is_empty())
            })
            || self.setups.iter().any(|s| {
                !s.expressions.is_empty() || s.operations.iter().any(|o| !o.expressions.is_empty())
            })
    }

    /// Every formula of the job's, a variable's among them, with whose it
    /// is and the setting it is for (empty for a variable).
    pub fn formulas(&self) -> Vec<(ExpressionOf, &str, &str)> {
        let mut out: Vec<(ExpressionOf, &str, &str)> = Vec::new();
        for (name, v) in &self.variables {
            if let Variable::Formula(text) = v {
                out.push((ExpressionOf::Variable(name.clone()), "", text));
            }
        }
        fn each<'a>(
            out: &mut Vec<(ExpressionOf, &'a str, &'a str)>,
            of: &ExpressionOf,
            map: &'a BTreeMap<String, String>,
        ) {
            out.extend(
                map.iter()
                    .map(|(s, t)| (of.clone(), s.as_str(), t.as_str())),
            );
        }
        for m in &self.models {
            each(
                &mut out,
                &ExpressionOf::Model(m.name.clone()),
                &m.expressions,
            );
        }
        for layout in &self.layouts {
            for (index, part) in layout.parts.iter().enumerate() {
                let of = ExpressionOf::Part {
                    layout: layout.name.clone(),
                    index,
                    model: part.model.clone(),
                };
                each(&mut out, &of, &part.expressions);
            }
            for s in &layout.stocks {
                let of = ExpressionOf::Stock {
                    layout: layout.name.clone(),
                    stock: s.name.clone(),
                };
                each(&mut out, &of, &s.expressions);
            }
        }
        for setup in &self.setups {
            let of = ExpressionOf::Setup(setup.name.clone());
            each(&mut out, &of, &setup.expressions);
            for (index, op) in setup.operations.iter().enumerate() {
                let of = ExpressionOf::Operation {
                    setup: setup.name.clone(),
                    index,
                };
                each(&mut out, &of, &op.expressions);
            }
        }
        out
    }

    /// Every formula that reads the name `name`, with whose it is and the
    /// setting it is for (empty for a variable): what removing or renaming
    /// a variable of that name touches. One that cannot be read is not among
    /// them, since where it reads what cannot be told.
    pub fn readers_of(&self, name: &str) -> Vec<(ExpressionOf, String)> {
        self.formulas()
            .into_iter()
            .filter(|(_, _, text)| {
                Expr::parse(text).is_ok_and(|e| e.names().iter().any(|(n, _)| *n == name))
            })
            .map(|(of, setting, _)| (of, setting.to_string()))
            .collect()
    }

    /// Give variable `from` the name `to`, and every formula that reads it
    /// read it by that name: the name changed where it is read and nothing
    /// else in the text, as [`crate::expr::rename`] does. A formula
    /// that cannot be read is left as it is. Refused, changing nothing,
    /// where the job has no variable `from`, or `to` cannot be a variable's
    /// name or is one already.
    pub fn rename_variable(&mut self, from: &str, to: &str) -> Result<(), String> {
        if !self.variables.contains_key(from) {
            return Err(format!("the job has no variable '{from}'"));
        }
        if from == to {
            return Ok(());
        }
        if let Some(why) = variable_name_fault(to) {
            return Err(why);
        }
        if self.variables.contains_key(to) {
            return Err(format!("the job has a variable '{to}' already"));
        }
        let rename = |map: &mut BTreeMap<String, String>| {
            for text in map.values_mut() {
                if let Some(new) = crate::expr::rename(text, from, to) {
                    *text = new;
                }
            }
        };
        if let Some(v) = self.variables.remove(from) {
            self.variables.insert(to.to_string(), v);
        }
        for v in self.variables.values_mut() {
            if let Variable::Formula(text) = v
                && let Some(new) = crate::expr::rename(text, from, to)
            {
                *text = new;
            }
        }
        for m in &mut self.models {
            rename(&mut m.expressions);
        }
        for layout in &mut self.layouts {
            for part in &mut layout.parts {
                rename(&mut part.expressions);
            }
            for s in &mut layout.stocks {
                rename(&mut s.expressions);
            }
        }
        for setup in &mut self.setups {
            rename(&mut setup.expressions);
            for op in &mut setup.operations {
                rename(&mut op.expressions);
            }
        }
        Ok(())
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
