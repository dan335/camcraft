//! Which of a form's settings differ from their defaults, and putting them back.
//!
//! A form is bound to what it edits and to that thing's default: an operation
//! and the one a new operation with its tool would be, a setup and a new setup,
//! and so on. Both are read as a job file has them, and each setting is named by
//! its place there (`passes.stepover`, `linking.ramp_angle`, a strategy's own
//! `order`), so one mechanism serves every form and every kind of thing, nested
//! settings and a strategy's own among them, with nothing written for any one
//! field. A setting that differs has its label in amber and a ↺ that puts the
//! default's back: copied in where the setting is, and the thing read again, as
//! a job file is read.
//!
//! A form whose thing keeps formulas ([`Defaults::formulas`]) lets every number
//! field of it keep one: typed into the field, a formula that reads a name is
//! kept as its setting's ([`crate::ui::typed`]); a row of one number has an ƒx
//! to start one too. A formula kept shows beside its field, or, in a row of
//! several numbers, on a line of its own under the row.

use std::collections::{BTreeMap, HashMap};
use std::marker::PhantomData;
use std::sync::{LazyLock, Mutex, PoisonError};

use camcraft_core::job::quantity::Quantity;
use camcraft_core::job::settings::{at, put};
use eframe::egui;
use serde::Serialize;
use serde::de::DeserializeOwned;
use toml::{Table, Value};

use crate::help::{Help, Topic};
use crate::ui::formulas::{FormulaHelp, Formulas, Keeping};
use crate::ui::typed;
use crate::ui::widgets::{self, ExpressionEdit};

/// A form's thing and its default, as a job file has them, and the settings
/// asked to go back to the default while the form was drawn.
pub struct Defaults<T> {
    now: Table,
    default: Table,
    /// The default with each optional group this thing has given as giving it
    /// starts it ([`Defaults::started`]): what the settings in a group are
    /// against. The group's being given at all is against `default`.
    started: Option<Table>,
    resets: Vec<(String, Layer)>,
    /// Its settings' formulas, for a thing that keeps them
    /// ([`Defaults::formulas`]).
    expressions: Option<Expressions>,
    /// The settings drawn with [`Defaults::cell`] whose formulas go on a row
    /// of their own ([`Defaults::formula_rows`]).
    under: Vec<String>,
    of: PhantomData<T>,
    /// Every setting the form asked about, for the tests to check each names
    /// one ([`ASKED`]).
    #[cfg(test)]
    asked: std::cell::RefCell<Vec<String>>,
}

#[cfg(test)]
thread_local! {
    /// Every setting a form asked about as it was drawn, by the kind of thing it
    /// is of, and whether it names a setting there: a path mistyped would show
    /// nothing as changed, and say nothing of it.
    pub static ASKED: std::cell::RefCell<Vec<(&'static str, String, bool)>> =
        const { std::cell::RefCell::new(Vec::new()) };
    /// Every number field a form's rows drew, as the row's setting and the
    /// field's place in it, and the settings it may keep a formula for: none
    /// for a field that may keep none.
    pub static FORMULA_FIELDS: std::cell::RefCell<Vec<(String, usize, Vec<String>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(all(test, feature = "ui-snapshots"))]
thread_local! {
    /// Every row a form drew, for the tests to hold each to its setting's
    /// entry ([`camcraft_core::job::entries`]).
    pub static ROWS: std::cell::RefCell<Vec<Row>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A row a form drew, as the tests read it ([`ROWS`]).
#[cfg(all(test, feature = "ui-snapshots"))]
#[derive(Debug, Clone)]
pub struct Row {
    /// The setting it edits, as the form names it (`passes.stepover`, a
    /// strategy's own `order`, several with commas between).
    pub path: String,
    /// Its label as shown.
    pub label: String,
    /// Its help topic's title and text.
    pub topic: (String, String),
    /// What it said the value is where it is left out, where it may be.
    pub absent: Option<String>,
}

/// Note a row drawn, for the tests ([`ROWS`]).
#[cfg(all(test, feature = "ui-snapshots"))]
fn note_row(path: &str, label: &str, topic: &Topic, absent: Option<String>) {
    ROWS.with(|r| {
        r.borrow_mut().push(Row {
            path: path.to_string(),
            label: label.to_string(),
            topic: (topic.title.to_string(), topic.text.to_string()),
            absent,
        });
    });
}

impl<T: Serialize + DeserializeOwned> Defaults<T> {
    /// `value`'s settings against `default`'s. Something that cannot be read
    /// as a job file has it shows nothing as changed.
    pub fn of(value: &T, default: &T) -> Self {
        let table = |v: &T| Table::try_from(v).unwrap_or_default();
        Self {
            now: table(value),
            default: table(default),
            started: None,
            resets: Vec::new(),
            expressions: None,
            under: Vec::new(),
            of: PhantomData,
            #[cfg(test)]
            asked: std::cell::RefCell::default(),
        }
    }

    /// With `started`, the default with each optional group (tabs, a
    /// pocket's finishing passes, leads) this thing has given as ticking it
    /// starts it: the settings in a group are against what they start as,
    /// and the group's being given at all against the default
    /// ([`Defaults::reset_group`]).
    pub fn started(mut self, started: &T) -> Self {
        self.started = Some(Table::try_from(started).unwrap_or_default());
        self
    }

    /// With every number field able to keep a formula, for a thing that keeps
    /// its formulas under its own `expressions`, as an operation and a setup
    /// do: `f` says why any cannot be worked out, what they may read, and which
    /// settings may keep one.
    pub fn formulas(mut self, f: Formulas) -> Self {
        let given = self
            .now
            .get("expressions")
            .and_then(Value::as_table)
            .map(|t| {
                t.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        self.expressions = Some(Expressions::new(f, given, String::new(), true));
        self
    }

    /// As [`Defaults::formulas`], for a form of a part of a thing, at
    /// `prefix` in it (`transform.`), whose formulas, `kept`, are the thing's
    /// and not the part's: a stock's shape, a model's transform. They are put
    /// back with [`Defaults::apply_kept`].
    pub fn formulas_kept(
        mut self,
        f: Formulas,
        kept: &BTreeMap<String, String>,
        prefix: &str,
    ) -> Self {
        let given = kept
            .iter()
            .filter_map(|(k, v)| Some((k.strip_prefix(prefix)?.to_string(), v.clone())))
            .collect();
        self.expressions = Some(Expressions::new(f, given, prefix.to_string(), false));
        self
    }

    /// Whether the setting at `path` may keep a formula here: one number, a
    /// place in a list of numbers among them, of a thing that keeps formulas,
    /// that its kind of thing may have one for. Not a place in a list of
    /// things (a surface group's, a sheet's part's): its place, which names
    /// its formula, moves when one before it is taken out.
    fn keeps(&self, path: &str) -> bool {
        self.quantity(path).is_some()
    }

    /// What the setting at `path` measures, where it may keep a formula here
    /// ([`Defaults::keeps`]).
    fn quantity(&self, path: &str) -> Option<Quantity> {
        let e = self.expressions.as_ref()?;
        let mut keys = path.split('.').peekable();
        while let Some(k) = keys.next() {
            if k.parse::<usize>().is_ok() && keys.peek().is_some() {
                return None;
            }
        }
        if path.contains(',') {
            return None;
        }
        (e.keeps)(&format!("{}{path}", e.prefix))
    }

    /// What a new formula for the setting at `path` starts as, the number it
    /// holds, where the setting may keep one ([`Defaults::keeps`]): a length
    /// or a feed in the job's unit, which a formula's bare number is read
    /// in, so the formula comes to what the field held. Empty where it holds
    /// none yet.
    fn expression_start(&self, path: &str) -> Option<String> {
        let quantity = self.quantity(path)?;
        let unit = match &self.expressions {
            Some(e) if quantity.measured() => e.unit,
            _ => 1.0,
        };
        Some(
            match at(&self.now, path).or_else(|| at(&self.default, path)) {
                Some(Value::Float(v)) => bare(*v, unit),
                Some(Value::Integer(v)) if unit.to_bits() == 1.0_f64.to_bits() => v.to_string(),
                // A length kept as a whole number of millimetres.
                #[allow(clippy::cast_precision_loss)]
                Some(Value::Integer(v)) => bare(*v as f64, unit),
                _ => String::new(),
            },
        )
    }

    /// The settings the `k`th of `fields` number fields drawn in the row for
    /// `path` edits, that may keep a formula: the `k`th of several named with
    /// commas; the `k`th place of a list of as many numbers; every place of a
    /// list drawn as one field (a scale kept even); the setting itself, for
    /// one number.
    fn targets(&self, path: &str, k: usize, fields: usize) -> Vec<String> {
        let one = |p: &str| {
            if self.keeps(p) {
                vec![p.to_string()]
            } else {
                Vec::new()
            }
        };
        if path.contains(',') {
            return path
                .split(',')
                .nth(k)
                .map(|p| one(p.trim()))
                .unwrap_or_default();
        }
        let list = at(&self.now, path)
            .or_else(|| at(&self.default, path))
            .and_then(Value::as_array)
            .map(Vec::len);
        match list {
            Some(n) if fields == n => one(&format!("{path}.{k}")),
            Some(n) if fields == 1 => (0..n).flat_map(|i| one(&format!("{path}.{i}"))).collect(),
            Some(_) => Vec::new(),
            // A list left out at its default (a sheet's corner at the
            // origin): a place in it, where there is more than one field.
            None if fields > 1 => one(&format!("{path}.{k}")),
            None if k == 0 => one(path),
            None => Vec::new(),
        }
    }

    /// What a setting is against: what its group started as, where it is in
    /// one, or the default.
    fn against(&self) -> &Table {
        self.started.as_ref().unwrap_or(&self.default)
    }

    /// Whether the setting at `path` differs from the default's: or any of
    /// them, for a row that edits several, named with commas between
    /// (`slope_from,slope_to`).
    pub fn changed(&self, path: &str) -> bool {
        #[cfg(test)]
        self.asked
            .borrow_mut()
            .extend(path.split(',').map(|p| p.trim().to_string()));
        path.split(',')
            .map(str::trim)
            .any(|p| at(&self.now, p) != at(self.against(), p) && !self.required(p))
    }

    /// Whether `path` names a setting of `T`: one this thing or its default
    /// writes, or, where neither does (a setting not given), one a plain value
    /// put there is read as and written back at.
    #[cfg(test)]
    fn names_a_setting(&self, path: &str) -> bool {
        if at(&self.now, path).is_some() || at(&self.default, path).is_some() {
            return true;
        }
        let tries = [
            Value::Float(1.0),
            Value::Integer(1),
            Value::Boolean(true),
            Value::String("1".into()),
            Value::Array(vec![Value::Float(1.0), Value::Float(1.0)]),
        ];
        let read = |v: Value| {
            let mut table = self.default.clone();
            put(&mut table, path, Some(v));
            Value::Table(table).try_into::<T>()
        };
        if tries.into_iter().any(|v| {
            read(v)
                .ok()
                .and_then(|back| Table::try_from(&back).ok())
                .is_some_and(|written| at(&written, path).is_some())
        }) {
            return true;
        }
        // A setting written as a table or a name, at its default not written
        // at all: something no setting could be is refused as the wrong kind
        // of value there, where a name that is no setting is refused as that.
        match read(Value::String("\u{1}".into())) {
            Err(e) => !e.to_string().contains("unknown field"),
            Ok(_) => false,
        }
    }

    /// Whether the setting at `path` is one a job file must give: it has no
    /// default to differ from, or go back to, as a tool's diameter has none.
    /// Found by reading the default without it, once for each kind of thing
    /// and setting.
    fn required(&self, path: &str) -> bool {
        // In a group ticked to give it, what ticking starts it as is its
        // default, though the group's own kind must have it.
        if let Some(started) = &self.started {
            let group = path.rsplit_once('.').map(|(parent, _)| parent);
            if group.is_some_and(|g| at(started, g).is_some() && at(&self.default, g).is_none()) {
                return false;
            }
        }
        static FOUND: LazyLock<Mutex<HashMap<(&'static str, String), bool>>> =
            LazyLock::new(Mutex::default);
        let key = (std::any::type_name::<T>(), path.to_string());
        if let Some(&known) = FOUND
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
        {
            return known;
        }
        let mut without = self.against().clone();
        put(&mut without, path, None);
        let required = Value::Table(without).try_into::<T>().is_err();
        FOUND
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, required);
        required
    }

    /// A row of a form, as [`widgets::row`], for the setting at `path`.
    pub fn row<R>(
        &mut self,
        ui: &mut egui::Ui,
        topic: &Topic,
        path: &str,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        self.row_as(ui, topic.title, topic, path, add)
    }

    /// As [`Defaults::row`], labelled `text`.
    pub fn row_as<R>(
        &mut self,
        ui: &mut egui::Ui,
        text: &str,
        topic: &Topic,
        path: &str,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        self.row_inner(ui, (text, topic), path, None, add)
    }

    /// As [`Defaults::row`], for a row whose number fields edit `fields`, in
    /// the order they are drawn, as a height's row edits its offset beside the
    /// height it is measured from (`heights.top.offset`): each may keep a
    /// formula of its own.
    pub fn row_of<R>(
        &mut self,
        ui: &mut egui::Ui,
        topic: &Topic,
        path: &str,
        fields: &[&str],
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        self.row_inner(ui, (topic.title, topic), path, Some(fields), add)
    }

    /// A row for the setting at `path`, its number fields editing `fields`
    /// where given, or as [`Defaults::targets`] tells from the path.
    fn row_inner<R>(
        &mut self,
        ui: &mut egui::Ui,
        (text, topic): (&str, &Topic),
        path: &str,
        fields: Option<&[&str]>,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        let changed = self.changed(path);
        // The one setting whose formula is beside its field, for a row of one.
        let single: Option<String> = match fields {
            Some([one]) => Some((*one).to_string()),
            Some(_) => None,
            None => Some(path.to_string()),
        };
        let start = single.as_deref().and_then(|p| self.expression_start(p));
        let single = single.filter(|_| start.is_some());
        let (givens, faults, help) = match &self.expressions {
            Some(e) => (e.given.clone(), e.faults.clone(), Some(e.help.clone())),
            None => (BTreeMap::new(), HashMap::new(), None),
        };
        let given = |p: &str| givens.get(p).cloned();
        let fault = |p: &str| faults.get(p).cloned();
        let (one, one_fault) = match &single {
            Some(p) => (given(p), fault(p)),
            None => (None, None),
        };
        let mut edit = None;
        // A formula too long to read beside its field goes on a line of its
        // own under the row, as wide as the form.
        let mut under = false;
        #[cfg(all(test, feature = "ui-snapshots"))]
        widgets::ABSENT.with(|a| a.borrow_mut().take());
        // Which of its fields' settings keep a formula now, for each to show
        // its ƒ.
        let with_formula: Vec<usize> = match fields {
            Some(fields) => (0..fields.len())
                .filter(|k| fields.get(*k).is_some_and(|p| givens.contains_key(*p)))
                .collect(),
            None => {
                let n = at(&self.now, path)
                    .or_else(|| at(&self.default, path))
                    .and_then(Value::as_array)
                    .map_or(1, Vec::len);
                (0..n)
                    .filter(|k| {
                        self.targets(path, *k, n)
                            .iter()
                            .any(|t| givens.contains_key(t))
                    })
                    .collect()
            }
        };
        let opens = typed::Opens {
            key: Some(egui::Id::new(("setting", path))),
            lines: true,
            formulas: true,
            with_formula,
        };
        let ((out, reset), drawn) = typed::row(opens, || {
            widgets::setting_row(ui, text, topic, changed, |ui| {
                // The field shows what its formula comes to; a number typed
                // over it takes the formula's place ([`Defaults::apply`]).
                let out = add(ui);
                #[cfg(all(test, feature = "ui-snapshots"))]
                note_row(
                    path,
                    text,
                    topic,
                    widgets::ABSENT.with(|a| a.borrow_mut().take()),
                );
                // Not beside a setting left out, which shows no field: an
                // optional height that says what it is without one.
                let drew = typed::fields_so_far() > 0;
                under = one
                    .as_deref()
                    .is_some_and(|text| !widgets::formula_fits(ui, text));
                if let (true, false, Some(start), Some(help), Some(p)) =
                    (drew, under, &start, &help, &single)
                {
                    let id = ui.id().with(("expression", p.as_str()));
                    edit = widgets::expression(
                        ui,
                        id,
                        one.as_deref(),
                        one_fault.as_deref(),
                        Some(start),
                        help,
                    );
                }
                out
            })
        });
        if reset {
            self.push(path, Layer::Started);
        }
        // What each field typed into keeps, and the formulas of a row of
        // several numbers, each on a line under it.
        let targets: Vec<Vec<String>> = (0..drawn.fields)
            .map(|k| match fields {
                Some(fields) => fields
                    .get(k)
                    .filter(|p| self.keeps(p))
                    .map(|p| vec![(*p).to_string()])
                    .unwrap_or_default(),
                None => self.targets(path, k, drawn.fields),
            })
            .collect();
        #[cfg(test)]
        FORMULA_FIELDS.with(|f| {
            let mut f = f.borrow_mut();
            for (k, t) in targets.iter().enumerate() {
                f.push((path.to_string(), k, t.clone()));
            }
        });
        let mut edits: Vec<(String, ExpressionEdit)> = match (&single, edit) {
            (Some(p), Some(e)) => vec![(p.clone(), e)],
            _ => Vec::new(),
        };
        for (k, text) in drawn.typed {
            let to = targets.get(k).map_or(&[][..], Vec::as_slice);
            if to.is_empty() {
                refuse_formula(ui, &drawn.ids, k, text);
                continue;
            }
            for t in to {
                edits.push((t.clone(), ExpressionEdit::To(text.clone())));
            }
        }
        if let Some(help) = &help {
            for t in targets.iter().flatten() {
                // Beside its field already, where it reads whole there.
                if single.as_deref() == Some(t.as_str()) && !under {
                    continue;
                }
                let now = edits
                    .iter()
                    .rev()
                    .find(|(p, _)| p == t)
                    .and_then(|(_, e)| match e {
                        ExpressionEdit::To(text) => Some(text.clone()),
                        ExpressionEdit::Dropped => None,
                    })
                    .or_else(|| given(t));
                let Some(text) = now else {
                    continue;
                };
                ui.label(widgets::hint_text(part_name(t)));
                let id = ui.id().with(("expression", t.as_str()));
                let r = ui
                    .horizontal(|ui| {
                        widgets::to_the_edge(ui);
                        widgets::expression(ui, id, Some(&text), fault(t).as_deref(), None, help)
                    })
                    .inner;
                ui.end_row();
                if let Some(e) = r {
                    edits.push((t.clone(), e));
                }
            }
        }
        if let Some(e) = self.expressions.as_mut() {
            e.edits.extend(edits);
        }
        out
    }

    /// The field for the one number setting at `path`, drawn by `add`, for a
    /// form laid out its own way, which draws its labels itself: what is
    /// typed into it that reads a name kept as the setting's formula, and its
    /// ƒx beside it, or the formula it keeps where that reads whole there. One
    /// that does not is drawn on a row of its own under the form's row, by
    /// [`Defaults::formula_rows`] once the form has ended the row.
    pub fn cell<R>(
        &mut self,
        ui: &mut egui::Ui,
        path: &str,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        #[cfg(test)]
        self.asked.borrow_mut().push(path.to_string());
        let start = self.expression_start(path);
        let (given, fault, help) = match &self.expressions {
            Some(e) => (
                e.given.get(path).cloned(),
                e.faults.get(path).cloned(),
                Some(e.help.clone()),
            ),
            None => (None, None, None),
        };
        let id = ui.id().with(("expression", path));
        let mut edit = None;
        let mut under = false;
        let opens = typed::Opens {
            key: Some(egui::Id::new(("setting", path))),
            lines: false,
            formulas: true,
            with_formula: if given.is_some() { vec![0] } else { Vec::new() },
        };
        let (out, drawn) = typed::row(opens, || {
            ui.horizontal(|ui| {
                let out = add(ui);
                if let Some(help) = &help {
                    match &given {
                        Some(text) if widgets::formula_fits(ui, text) => {
                            edit = widgets::expression(
                                ui,
                                id,
                                Some(text),
                                fault.as_deref(),
                                None,
                                help,
                            );
                        }
                        Some(_) => under = true,
                        None => {
                            if let Some(start) = &start {
                                edit = widgets::expression(ui, id, None, None, Some(start), help);
                            }
                        }
                    }
                }
                out
            })
            .inner
        });
        if under {
            self.under.push(path.to_string());
        }
        let can = start.is_some();
        #[cfg(test)]
        FORMULA_FIELDS.with(|f| {
            let mut f = f.borrow_mut();
            for k in 0..drawn.fields {
                let t = if can && k == 0 {
                    vec![path.to_string()]
                } else {
                    Vec::new()
                };
                f.push((path.to_string(), k, t));
            }
        });
        let mut edits: Vec<(String, ExpressionEdit)> =
            edit.map(|e| (path.to_string(), e)).into_iter().collect();
        for (k, text) in drawn.typed {
            if can && k == 0 {
                edits.push((path.to_string(), ExpressionEdit::To(text)));
            } else {
                refuse_formula(ui, &drawn.ids, k, text);
            }
        }
        if let Some(e) = self.expressions.as_mut() {
            e.edits.extend(edits);
        }
        out
    }

    /// The formulas of the fields drawn with [`Defaults::cell`] since the last
    /// call that do not read whole beside their fields, each on a row of its
    /// own of a form's grid: `leading` empty cells, a cell naming the setting,
    /// then the formula as wide as the row has room for. Called once the form
    /// has ended the row they are of.
    pub fn formula_rows(&mut self, ui: &mut egui::Ui, leading: usize) {
        let under = std::mem::take(&mut self.under);
        let Some(e) = &self.expressions else {
            return;
        };
        let help = e.help.clone();
        let mut edits = Vec::new();
        for path in under {
            let Some(text) = e.given.get(&path) else {
                continue;
            };
            for _ in 0..leading {
                ui.label("");
            }
            ui.label(widgets::hint_text(setting_name(&path)));
            let id = ui.id().with(("expression", path.as_str()));
            let fault = e.faults.get(&path).cloned();
            let r = ui
                .horizontal(|ui| {
                    widgets::to_the_edge(ui);
                    widgets::expression(ui, id, Some(text), fault.as_deref(), None, &help)
                })
                .inner;
            ui.end_row();
            if let Some(edit) = r {
                edits.push((path, edit));
            }
        }
        if let Some(e) = self.expressions.as_mut() {
            e.edits.extend(edits);
        }
    }

    /// Ask for the settings at `path` to go back, from `layer`.
    fn push(&mut self, path: &str, layer: Layer) {
        self.resets
            .extend(path.split(',').map(|p| (p.trim().to_string(), layer)));
    }

    /// Whether the optional group at `path` is given where the default has
    /// none, or not where it has one.
    pub fn group_changed(&self, path: &str) -> bool {
        #[cfg(test)]
        self.asked.borrow_mut().push(path.to_string());
        at(&self.now, path).is_some() != at(&self.default, path).is_some()
    }

    /// A ↺ for the optional group at `path`, beside the box ticked to give
    /// it, where giving it or not differs from the default: back to that.
    pub fn reset_group(&mut self, ui: &mut egui::Ui, path: &str) {
        if self.group_changed(path) && widgets::reset_button(ui).clicked() {
            self.push(path, Layer::Default);
        }
    }

    /// A box ticked to give the optional group at `path`, labelled `label`,
    /// with its ↺ beside it: ticked, the group is given as it starts;
    /// unticked, it is taken away. Its rows, if it is given, follow a little
    /// below.
    pub fn optional_group<G: Default>(
        &mut self,
        ui: &mut egui::Ui,
        topic: &Topic,
        path: &str,
        label: &str,
        group: &mut Option<G>,
    ) {
        let mut on = group.is_some();
        #[cfg(all(test, feature = "ui-snapshots"))]
        note_row(path, topic.title, topic, None);
        ui.horizontal(|ui| {
            ui.checkbox(&mut on, label).help(topic);
            self.reset_group(ui, path);
        });
        match (on, group.is_some()) {
            (true, false) => *group = Some(G::default()),
            (false, true) => *group = None,
            _ => {}
        }
        if group.is_some() {
            ui.add_space(crate::ui::theme::SPACE_2);
        }
    }

    /// A row for the optional group at `path`, its label and ↺ as
    /// [`Defaults::reset_group`] has them.
    pub fn group_row<R>(
        &mut self,
        ui: &mut egui::Ui,
        topic: &Topic,
        path: &str,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        let changed = self.group_changed(path);
        #[cfg(all(test, feature = "ui-snapshots"))]
        note_row(path, topic.title, topic, None);
        let (out, reset) = widgets::setting_row(ui, topic.title, topic, changed, add);
        if reset {
            self.push(path, Layer::Default);
        }
        out
    }

    /// `text`, amber where the setting at `path` differs: for a form laid out
    /// its own way, which draws its labels itself.
    pub fn tint(&self, text: egui::RichText, path: &str) -> egui::RichText {
        if self.changed(path) {
            text.color(crate::ui::theme::egui_color(crate::ui::theme::accent()))
        } else {
            text
        }
    }

    /// A ↺ for the setting at `path`, where it differs, after whatever else
    /// edits it, such as a box ticked to have it at all.
    pub fn reset(&mut self, ui: &mut egui::Ui, path: &str) {
        if self.changed(path) && widgets::reset_button(ui).clicked() {
            self.push(path, Layer::Started);
        }
    }

    /// Put back into `value` the default's settings ↺ was clicked for. Called
    /// once the form is drawn.
    pub fn apply(mut self, value: &mut T) {
        #[cfg(test)]
        {
            let asked: Vec<String> = self.asked.borrow().clone();
            let found: Vec<_> = asked
                .into_iter()
                .map(|p| {
                    let names = self.names_a_setting(&p);
                    (std::any::type_name::<T>(), p, names)
                })
                .collect();
            ASKED.with(|a| a.borrow_mut().extend(found));
        }
        let edits = self.expression_edits(value);
        if self.expressions.as_ref().is_some_and(|e| e.inside) {
            put_inside(value, &edits);
        }
        self.apply_resets(value);
    }

    /// As [`Defaults::apply`], for a form whose formulas are kept elsewhere
    /// ([`Defaults::formulas_kept`]): put into `kept`.
    pub fn apply_kept(mut self, value: &mut T, kept: &mut BTreeMap<String, String>) {
        let edits = self.expression_edits(value);
        let prefix = self
            .expressions
            .as_ref()
            .map(|e| e.prefix.clone())
            .unwrap_or_default();
        for (path, edit) in edits {
            let path = format!("{prefix}{path}");
            match edit {
                ExpressionEdit::To(text) => kept.insert(path, text),
                ExpressionEdit::Dropped => kept.remove(&path),
            };
        }
        self.apply(value);
    }

    /// Put back into `value` the default's settings ↺ was clicked for.
    fn apply_resets(self, value: &mut T) {
        if self.resets.is_empty() {
            return;
        }
        let Ok(mut now) = Table::try_from(&*value) else {
            return;
        };
        for (path, layer) in &self.resets {
            put(&mut now, path, at(self.layer(*layer), path).cloned());
        }
        if let Ok(back) = Value::Table(now).try_into::<T>() {
            *value = back;
            return;
        }
        // A setting that decides which others there are, such as a stock's
        // shape, cannot go back alone: what it belongs to goes back whole,
        // with everything it decides.
        let Ok(mut now) = Table::try_from(&*value) else {
            return;
        };
        for (path, layer) in &self.resets {
            let from = self.layer(*layer);
            match path.rsplit_once('.') {
                Some((parent, _)) => put(&mut now, parent, at(from, parent).cloned()),
                None => now = from.clone(),
            }
        }
        if let Ok(back) = Value::Table(now).try_into::<T>() {
            *value = back;
        }
    }
}

impl<T: Serialize + DeserializeOwned> Defaults<T> {
    /// What the form did to the formulas, now `value` is edited. A setting
    /// put back to its default goes back to the default's formula, or has
    /// none if the default has none; one typed over loses its formula, rather
    /// than have it worked out again over what was typed. Each once: the
    /// form's formulas are left with none to do again.
    fn expression_edits(&mut self, value: &T) -> Vec<(String, ExpressionEdit)> {
        let Some(e) = &mut self.expressions else {
            return Vec::new();
        };
        let Ok(now) = Table::try_from(value) else {
            return Vec::new();
        };
        let default_of = |path: &str| {
            self.default
                .get("expressions")
                .and_then(|t| t.get(path))
                .and_then(Value::as_str)
                .map(str::to_string)
        };
        let reset = self.resets.iter().map(|(path, _)| {
            let edit = default_of(path).map_or(ExpressionEdit::Dropped, ExpressionEdit::To);
            (path.clone(), edit)
        });
        let typed_over = e
            .given
            .keys()
            .filter(|path| !e.edits.iter().any(|(p, _)| p == *path))
            .filter(|path| at(&now, path) != at(&self.now, path))
            .map(|path| (path.clone(), ExpressionEdit::Dropped));
        let edits: Vec<_> = e
            .edits
            .iter()
            .cloned()
            .chain(reset)
            .chain(typed_over)
            .collect();
        e.edits.clear();
        e.given.clear();
        edits
    }
}

/// Refuse `text`, a formula typed into the field at place `k` of a row
/// whose fields are named `ids`, where its setting may keep none.
fn refuse_formula(ui: &egui::Ui, ids: &[egui::Id], k: usize, text: String) {
    if let Some(id) = ids.get(k) {
        crate::ui::field::refuse(ui.ctx(), *id, text, "a formula cannot be kept here".into());
    }
}

/// Put `edits` into the formulas `value` keeps under its own `expressions`.
fn put_inside<T: Serialize + DeserializeOwned>(value: &mut T, edits: &[(String, ExpressionEdit)]) {
    if edits.is_empty() {
        return;
    }
    let Ok(mut now) = Table::try_from(&*value) else {
        return;
    };
    let mut given: Table = now
        .remove("expressions")
        .and_then(|v| v.as_table().cloned())
        .unwrap_or_default();
    for (path, edit) in edits {
        match edit {
            ExpressionEdit::To(text) => given.insert(path.clone(), Value::String(text.clone())),
            ExpressionEdit::Dropped => given.remove(path),
        };
    }
    if !given.is_empty() {
        now.insert("expressions".into(), Value::Table(given));
    }
    if let Ok(back) = Value::Table(now).try_into::<T>() {
        *value = back;
    }
}

/// A setting as a person reads it, on a formula's row of its own: its
/// name, the list's where it is a place in a list (`size` for `size.2`).
fn setting_name(path: &str) -> String {
    let mut parts = path.rsplit('.');
    let last = parts.next().unwrap_or(path);
    let name = match last.parse::<usize>() {
        Ok(_) => parts.next().unwrap_or(last),
        Err(_) => last,
    };
    name.replace('_', " ")
}

/// A setting's last part as a person reads it, for its formula's line under
/// a row of several: X, Y or Z for a place in a list of three or two, its
/// name otherwise (`slope to`).
fn part_name(path: &str) -> String {
    let last = path.rsplit('.').next().unwrap_or(path);
    match last {
        "0" => "X".into(),
        "1" => "Y".into(),
        "2" => "Z".into(),
        other => other.replace('_', " "),
    }
}

/// `value`, kept in millimetres, as a formula's bare number in a job whose
/// unit is `unit` millimetres. In inches it is written to twelve figures:
/// 6.35 mm is 0.25, not the 0.24999999999999997 the division leaves.
fn bare(value: f64, unit: f64) -> String {
    if unit.to_bits() == 1.0_f64.to_bits() {
        return value.to_string();
    }
    let shown = value / unit;
    format!("{shown:.11e}")
        .parse::<f64>()
        .unwrap_or(shown)
        .to_string()
}

/// A form's thing's formulas ([`Defaults::formulas`]), each by its setting's
/// place in the form's thing.
struct Expressions {
    /// Each setting's, as the form was drawn.
    given: BTreeMap<String, String>,
    /// Why any cannot be worked out, by setting.
    faults: HashMap<String, String>,
    /// What the form did to them, to put in once it is drawn.
    edits: Vec<(String, ExpressionEdit)>,
    /// What they may read, for their hover.
    help: FormulaHelp,
    /// What the setting at a place in the whole thing measures, where it
    /// may keep one.
    keeps: Keeping,
    /// Millimetres in the job's unit.
    unit: f64,
    /// Where the form's thing is in the thing whose formulas they are.
    prefix: String,
    /// Whether they are kept under the form's thing's own `expressions`.
    inside: bool,
}

impl Expressions {
    fn new(f: Formulas, given: BTreeMap<String, String>, prefix: String, inside: bool) -> Self {
        let faults = f
            .faults
            .into_iter()
            .filter_map(|(k, v)| Some((k.strip_prefix(&prefix)?.to_string(), v)))
            .collect();
        Self {
            given,
            faults,
            edits: Vec::new(),
            help: f.help,
            keeps: f.keeps,
            unit: f.unit,
            prefix,
            inside,
        }
    }
}

/// Which of a form's defaults a setting goes back to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    /// The thing's default.
    Default,
    /// What the setting's group started as, where it is in one.
    Started,
}

impl<T> Defaults<T> {
    /// The default `layer` is.
    fn layer(&self, layer: Layer) -> &Table {
        match layer {
            Layer::Default => &self.default,
            Layer::Started => self.started.as_ref().unwrap_or(&self.default),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use camcraft_core::job::{Operation, StrategySpec};

    fn adaptive() -> Operation {
        Operation::new("rough", StrategySpec::named("adaptive").unwrap())
    }

    /// An adaptive operation's formulas, none faulting.
    fn formulas() -> Formulas {
        Formulas {
            faults: Vec::new(),
            help: FormulaHelp {
                names: Vec::new(),
                unit: "millimetres".into(),
            },
            keeps: std::rc::Rc::new(|p| camcraft_core::job::formula_setting(&adaptive(), p)),
            unit: 1.0,
        }
    }

    /// A number setting offers an expression, starting at what it holds,
    /// even at its default and so not written; others do not. One given is
    /// put in; a number typed over it takes its place; put back to the
    /// default, the setting has the default's expression again.
    #[test]
    fn an_expression_is_given_and_dropped_with_its_setting() {
        let def = adaptive();
        let mut op = adaptive();
        op.passes.stepover = 2.5;
        let d = Defaults::of(&op, &def).formulas(formulas());
        assert_eq!(
            d.expression_start("passes.stepover").as_deref(),
            Some("2.5")
        );
        assert!(
            d.expression_start("linking.safe_distance").is_some(),
            "at its default"
        );
        assert_eq!(d.expression_start("name"), None, "text");
        assert_eq!(
            d.expression_start("slope_from,slope_to"),
            None,
            "two at once"
        );
        assert_eq!(
            d.expression_start("surfaces.group.0.radial"),
            None,
            "in a list"
        );
        assert_eq!(
            Defaults::of(&op, &def).expression_start("passes.stepover"),
            None
        );
        // In a job in inches a formula's bare number is inches, so a length
        // or a feed starts as its inches and comes to what the field held;
        // an angle is degrees in any job.
        op.passes.stepover = 6.35;
        op.passes.feed = 2540.0;
        op.linking.ramp_angle = 2.5;
        let inches = Formulas {
            unit: 25.4,
            ..formulas()
        };
        let d = Defaults::of(&op, &def).formulas(inches);
        assert_eq!(
            d.expression_start("passes.stepover").as_deref(),
            Some("0.25")
        );
        assert_eq!(d.expression_start("passes.feed").as_deref(), Some("100"));
        assert_eq!(
            d.expression_start("linking.ramp_angle").as_deref(),
            Some("2.5")
        );

        let stepover = |op: &Operation| {
            op.expressions
                .get("passes.stepover")
                .map(String::as_str)
                .map(str::to_string)
        };
        let mut d = Defaults::of(&op, &def).formulas(formulas());
        if let Some(e) = d.expressions.as_mut() {
            e.edits.push((
                "passes.stepover".into(),
                ExpressionEdit::To("tool_diameter * 0.2".into()),
            ));
        }
        d.apply(&mut op);
        assert_eq!(stepover(&op).as_deref(), Some("tool_diameter * 0.2"));

        // A number typed over it takes its place.
        let d = Defaults::of(&op, &def).formulas(formulas());
        op.passes.stepover = 1.25;
        d.apply(&mut op);
        assert_eq!(stepover(&op), None);
        assert_eq!(op.passes.stepover, 1.25);

        // Put back, it is the default's again, expression and all.
        let mut d = Defaults::of(&op, &def).formulas(formulas());
        d.push("passes.stepover", Layer::Started);
        d.apply(&mut op);
        assert!(stepover(&op).is_some());
        assert_eq!(stepover(&op), stepover(&def));
        assert_eq!(op.passes.stepover, def.passes.stepover);
    }

    /// A setting is changed where it differs from the default's, nested or a
    /// strategy's own, and not where it is the same; put back, it is the
    /// default's, and nothing else moves.
    #[test]
    fn a_setting_differs_and_goes_back() {
        let def = adaptive();
        let mut op = adaptive();
        op.passes.stepover = 3.5;
        op.passes.stepdown = Some(12.7);
        op.linking.ramp_angle = 4.0;
        let d = Defaults::of(&op, &def);
        assert!(d.changed("passes.stepover"));
        assert!(
            d.changed("passes.stepdown"),
            "given where the default has none"
        );
        assert!(d.changed("linking.ramp_angle"));
        assert!(!d.changed("passes.feed"));
        assert!(!d.changed("direction"), "the strategy's own, as it was");

        let mut d = d;
        d.push("passes.stepover", Layer::Started);
        d.push("passes.stepdown", Layer::Started);
        d.apply(&mut op);
        assert_eq!(op.passes.stepover, def.passes.stepover);
        assert_eq!(op.passes.stepdown, def.passes.stepdown, "taken out again");
        assert_eq!(op.linking.ramp_angle, 4.0, "left as it was");
    }

    /// An optional group given where the default has none: given is the
    /// change, against the default; its settings are against what ticking
    /// it starts them as, and go back to that, the group kept; the group
    /// goes back to none.
    #[test]
    fn a_groups_settings_are_against_what_it_starts_as() {
        use camcraft_core::job::Tabs;
        let def = Operation::new("cut", StrategySpec::named("profile").unwrap());
        let mut op = def.clone();
        op.passes.tabs = Some(Tabs::default());
        let mut started = def.clone();
        started.passes.tabs = Some(Tabs::default());

        let d = Defaults::of(&op, &def).started(&started);
        assert!(d.group_changed("passes.tabs"));
        assert!(!d.changed("passes.tabs.width"), "as ticking starts it");

        if let Some(t) = &mut op.passes.tabs {
            t.width = 9.0;
        }
        let mut d = Defaults::of(&op, &def).started(&started);
        assert!(d.changed("passes.tabs.width"));
        d.push("passes.tabs.width", Layer::Started);
        d.apply(&mut op);
        assert_eq!(
            op.passes.tabs,
            Some(Tabs::default()),
            "the width back, the tabs kept"
        );

        let mut d = Defaults::of(&op, &def).started(&started);
        d.push("passes.tabs", Layer::Default);
        d.apply(&mut op);
        assert_eq!(op.passes.tabs, None);
    }

    /// A place in a list is a setting of its own: changed on its own, and
    /// put back on its own.
    #[test]
    fn a_place_in_a_list_goes_back() {
        use camcraft_core::job::{FixedBox, StockSpec};
        let def = StockSpec::FixedBox(FixedBox::centred([100.0, 60.0, 20.0]));
        let mut spec = StockSpec::FixedBox(FixedBox::centred([120.0, 60.0, 25.0]));
        let mut d = Defaults::of(&spec, &def);
        assert!(d.changed("size.0"));
        assert!(!d.changed("size.1"));
        d.push("size.0", Layer::Started);
        d.apply(&mut spec);
        assert_eq!(
            spec,
            StockSpec::FixedBox(FixedBox::centred([100.0, 60.0, 25.0]))
        );
    }

    /// A strategy's own setting, written beside the strategy's name, is one
    /// like any other.
    #[test]
    fn a_strategys_own_setting_goes_back() {
        let def = Operation::new("finish", StrategySpec::named("scallop").unwrap());
        let mut op = def.clone();
        if let StrategySpec::Scallop { slope_to, .. } = &mut op.strategy {
            *slope_to = 60.0;
        }
        let mut d = Defaults::of(&op, &def);
        assert!(d.changed("slope_to"), "{:?}", d.now);
        d.push("slope_to", Layer::Started);
        d.apply(&mut op);
        assert_eq!(op.strategy, def.strategy);
    }
}
