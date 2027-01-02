//! A form: a thing, its default and its formulas, its rows and fields each
//! named by the setting it edits; which of its settings differ from their
//! defaults, and putting them back.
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
//! A form whose thing keeps formulas ([`Form::formulas`]) lets every number
//! field of it keep one for the setting it names: the form gives its rows
//! what each setting's formula is and what a formula typed would come to
//! ([`crate::field::formula::Given`]), and puts in what the fields did to
//! them once it is drawn. A form of a thing that keeps none says why
//! ([`Form::keeps_none`]).

use std::collections::{BTreeMap, HashMap};
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::{LazyLock, Mutex, PoisonError};

use camcraft_job::settings::{at, put};
use eframe::egui;
use serde::Serialize;
use serde::de::DeserializeOwned;
use toml::{Table, Value};

use crate::field::choice;
use crate::field::formula::Given;
use crate::formulas::{Formulas, given_in};
use crate::help::{Help, Topic};
use crate::typed::{self, ExpressionEdit};
use crate::widgets;

/// A form's thing and its default, as a job file has them, and the settings
/// asked to go back to the default while the form was drawn.
pub struct Form<T> {
    now: Rc<Table>,
    default: Rc<Table>,
    /// The default with each optional group this thing has given as giving it
    /// starts it ([`Form::started`]): what the settings in a group are
    /// against. The group's being given at all is against `default`.
    started: Option<Rc<Table>>,
    resets: Vec<(String, Layer)>,
    /// Its settings' formulas, for a thing that keeps them
    /// ([`Form::formulas`]).
    expressions: Option<Expressions>,
    /// Why its settings keep no formula, where its thing keeps none.
    none: &'static str,
    /// What its rows give their fields, made as the first is drawn.
    form: Option<Rc<Given>>,
    of: PhantomData<T>,
    /// Every setting the form asked about, for the tests to check each names
    /// one ([`ASKED`]).
    #[cfg(any(test, feature = "testing"))]
    asked: std::cell::RefCell<Vec<String>>,
}

#[cfg(any(test, feature = "testing"))]
thread_local! {
    /// Every setting a form asked about as it was drawn, by the kind of thing it
    /// is of, and whether it names a setting there: a path mistyped would show
    /// nothing as changed, and say nothing of it.
    pub static ASKED: std::cell::RefCell<Vec<(&'static str, String, bool)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(any(test, feature = "testing"))]
thread_local! {
    /// Every row a form drew, for the tests to hold each to its setting's
    /// entry ([`camcraft_job::entries`]).
    pub static ROWS: std::cell::RefCell<Vec<Row>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A row a form drew, as the tests read it ([`ROWS`]).
#[cfg(any(test, feature = "testing"))]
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
#[cfg(any(test, feature = "testing"))]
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

impl<T: Serialize + DeserializeOwned> Form<T> {
    /// `value`'s settings against `default`'s. Something that cannot be read
    /// as a job file has it shows nothing as changed.
    pub fn of(value: &T, default: &T) -> Self {
        let table = |v: &T| Rc::new(Table::try_from(v).unwrap_or_default());
        Self {
            now: table(value),
            default: table(default),
            started: None,
            resets: Vec::new(),
            expressions: None,
            none: "this setting keeps no formula",
            form: None,
            of: PhantomData,
            #[cfg(any(test, feature = "testing"))]
            asked: std::cell::RefCell::default(),
        }
    }

    /// With `started`, the default with each optional group (tabs, a
    /// pocket's finishing passes, leads) this thing has given as ticking it
    /// starts it: the settings in a group are against what they start as,
    /// and the group's being given at all against the default
    /// ([`Form::reset_group`]).
    pub fn started(mut self, started: &T) -> Self {
        self.started = Some(Rc::new(Table::try_from(started).unwrap_or_default()));
        self
    }

    /// Its settings keep no formula, `why`: "a tool is in the library, which
    /// has no variables".
    pub fn keeps_none(mut self, why: &'static str) -> Self {
        self.none = why;
        self
    }

    /// With every number field able to keep a formula, for a thing that keeps
    /// its formulas under its own `expressions`, as an operation and a setup
    /// do: `f` says why any cannot be worked out, what they may read, and
    /// what one typed would come to.
    pub fn formulas(mut self, f: Formulas) -> Self {
        let given = given_in(&self.now);
        self.expressions = Some(Expressions::new(f, given, String::new(), true));
        self
    }

    /// As [`Form::formulas`], for a form of a part of a thing, at
    /// `prefix` in it (`transform.`), whose formulas, `kept`, are the thing's
    /// and not the part's: a stock's shape, a model's transform. They are put
    /// back with [`Form::apply_kept`].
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

    /// What its rows give their fields: its formulas, or why it keeps none.
    fn form(&mut self) -> Rc<Given> {
        if let Some(form) = &self.form {
            return Rc::clone(form);
        }
        let (now, against) = (
            Rc::clone(&self.now),
            Rc::clone(self.started.as_ref().unwrap_or(&self.default)),
        );
        let differs: Rc<dyn Fn(&str) -> bool> = Rc::new(move |path: &str| {
            path.split(',')
                .map(str::trim)
                .any(|p| at(&now, p) != at(&against, p))
        });
        let given = match &self.expressions {
            Some(e) => Given::new(
                Rc::clone(&e.formulas.owner),
                Rc::clone(&e.formulas.reads),
                (e.given.clone(), e.formulas.faults_under(&e.prefix)),
                &e.prefix,
                differs,
            ),
            None => Given::none(self.none, differs),
        };
        #[cfg(any(test, feature = "testing"))]
        let given = given.editing::<T>();
        let form = Rc::new(given);
        self.form = Some(Rc::clone(&form));
        form
    }

    /// What a setting is against: what its group started as, where it is in
    /// one, or the default.
    fn against(&self) -> &Table {
        self.started.as_deref().unwrap_or(&*self.default)
    }

    /// Whether the setting at `path` differs from the default's: or any of
    /// them, for a row that edits several, named with commas between
    /// (`slope_from,slope_to`).
    pub fn changed(&self, path: &str) -> bool {
        #[cfg(any(test, feature = "testing"))]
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
    #[cfg(any(test, feature = "testing"))]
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
            let mut table = (*self.default).clone();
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

    /// As [`Form::row`], labelled `text`.
    pub fn row_as<R>(
        &mut self,
        ui: &mut egui::Ui,
        text: &str,
        topic: &Topic,
        path: &str,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        let changed = self.changed(path);
        #[cfg(any(test, feature = "testing"))]
        choice::ABSENT.with(|a| a.borrow_mut().take());
        let opens = typed::Opens {
            key: Some(egui::Id::new(("setting", path))),
            lines: true,
            setting: Some(path.to_string()),
            form: Some(self.form()),
        };
        let ((out, reset), drawn) = typed::row(opens, || {
            widgets::setting_row(ui, text, topic, changed, |ui| {
                let out = add(ui);
                #[cfg(any(test, feature = "testing"))]
                note_row(
                    path,
                    text,
                    topic,
                    choice::ABSENT.with(|a| a.borrow_mut().take()),
                );
                out
            })
        });
        if reset {
            self.push(path, Layer::Started);
        }
        self.take_drawn(drawn);
        out
    }

    /// The fields `add` draws, for a form laid out its own way, which draws
    /// its labels itself: each edits the setting it names, or `path`, and
    /// may keep a formula for it as a row's fields may.
    pub fn field<R>(
        &mut self,
        ui: &mut egui::Ui,
        path: &str,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        #[cfg(any(test, feature = "testing"))]
        self.asked.borrow_mut().push(path.to_string());
        let opens = typed::Opens {
            key: Some(egui::Id::new(("setting", path))),
            lines: false,
            setting: Some(path.to_string()),
            form: Some(self.form()),
        };
        let (out, drawn) = typed::row(opens, || add(ui));
        self.take_drawn(drawn);
        out
    }

    /// What a row's fields did to their settings' formulas, to put in once
    /// the form is drawn, and the settings they asked to go back.
    fn take_drawn(&mut self, drawn: typed::Drawn) {
        for path in &drawn.resets {
            self.push(path, Layer::Started);
        }
        if let Some(e) = self.expressions.as_mut() {
            e.edits.extend(drawn.taken);
        }
    }

    /// Do to the formula of the setting at `follower` what the field of the
    /// one at `leader` did to its own, where the two were set by one formula
    /// or by none, and `follower`'s own field did nothing: whether they
    /// were, so the number may follow as well.
    pub fn formula_follows(&mut self, leader: &str, follower: &str) -> bool {
        let Some(e) = &mut self.expressions else {
            return true;
        };
        if e.given.get(leader) != e.given.get(follower)
            || e.edits.iter().any(|(path, _)| path == follower)
        {
            return false;
        }
        let same: Vec<_> = e
            .edits
            .iter()
            .filter(|(path, _)| path == leader)
            .map(|(_, edit)| (follower.to_string(), edit.clone()))
            .collect();
        e.edits.extend(same);
        true
    }

    /// Ask for the settings at `path` to go back, from `layer`.
    fn push(&mut self, path: &str, layer: Layer) {
        self.resets
            .extend(path.split(',').map(|p| (p.trim().to_string(), layer)));
    }

    /// Whether the optional group at `path` is given where the default has
    /// none, or not where it has one.
    pub fn group_changed(&self, path: &str) -> bool {
        #[cfg(any(test, feature = "testing"))]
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

    /// A box ticked to turn on the setting at `path`, labelled `label`, with
    /// its ↺ beside it: one a section is about, whose name is the section's.
    /// The rows that hang from it follow a little below, where it is `on`.
    pub fn switch(
        &mut self,
        ui: &mut egui::Ui,
        topic: &Topic,
        (path, label): (&str, &str),
        on: &mut bool,
    ) {
        #[cfg(any(test, feature = "testing"))]
        note_row(path, topic.title, topic, None);
        ui.horizontal(|ui| {
            typed::named(path, || choice::toggle(ui, on, label).help(topic));
            self.reset(ui, path);
        });
        if *on {
            ui.add_space(crate::theme::SPACE_2);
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
        self.optional_group_from(ui, topic, (path, label), group, G::default);
    }

    /// The same, the group given as `start` makes it when ticked: one that
    /// starts otherwise than its default, as tabs start in round inches in a
    /// job in inches.
    pub fn optional_group_from<G>(
        &mut self,
        ui: &mut egui::Ui,
        topic: &Topic,
        (path, label): (&str, &str),
        group: &mut Option<G>,
        start: impl FnOnce() -> G,
    ) {
        let mut on = group.is_some();
        #[cfg(any(test, feature = "testing"))]
        note_row(path, topic.title, topic, None);
        ui.horizontal(|ui| {
            typed::named(path, || choice::toggle(ui, &mut on, label).help(topic));
            self.reset_group(ui, path);
        });
        match (on, group.is_some()) {
            (true, false) => *group = Some(start()),
            (false, true) => *group = None,
            _ => {}
        }
        if group.is_some() {
            ui.add_space(crate::theme::SPACE_2);
        }
    }

    /// A row for the optional group at `path`, its label and ↺ as
    /// [`Form::reset_group`] has them.
    pub fn group_row<R>(
        &mut self,
        ui: &mut egui::Ui,
        topic: &Topic,
        path: &str,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        let changed = self.group_changed(path);
        #[cfg(any(test, feature = "testing"))]
        note_row(path, topic.title, topic, None);
        let (out, reset) = widgets::setting_row(ui, topic.title, topic, changed, |ui| {
            typed::named(path, || add(ui))
        });
        if reset {
            self.push(path, Layer::Default);
        }
        out
    }

    /// `text`, amber where the setting at `path` differs: for a form laid out
    /// its own way, which draws its labels itself.
    pub fn tint(&self, text: egui::RichText, path: &str) -> egui::RichText {
        if self.changed(path) {
            text.color(crate::theme::egui_color(crate::theme::accent()))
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
        #[cfg(any(test, feature = "testing"))]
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

    /// As [`Form::apply`], for a form whose formulas are kept elsewhere
    /// ([`Form::formulas_kept`]): put into `kept`.
    pub fn apply_kept(mut self, value: &mut T, kept: &mut BTreeMap<String, String>) {
        let edits = self.expression_edits(value);
        let prefix = self
            .expressions
            .as_ref()
            .map(|e| e.prefix.clone())
            .unwrap_or_default();
        take_kept(kept, &prefix, edits);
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

impl<T: Serialize + DeserializeOwned> Form<T> {
    /// What the form did to the formulas, now `value` is edited. A setting
    /// put back to its default goes back to the default's formula, or has
    /// none if the default has none, and so does each setting of a group put
    /// back; one typed over loses its formula, rather than have it worked out
    /// again over what was typed. Each once: the form's formulas are left
    /// with none to do again.
    fn expression_edits(&mut self, value: &T) -> Vec<(String, ExpressionEdit)> {
        let Some(e) = &mut self.expressions else {
            return Vec::new();
        };
        let Ok(now) = Table::try_from(value) else {
            return Vec::new();
        };
        let none = Table::new();
        let defaults = self
            .default
            .get("expressions")
            .and_then(Value::as_table)
            .unwrap_or(&none);
        // A group goes back with the formulas of the settings in it: one left
        // would give the group again.
        let reset = self.resets.iter().flat_map(|(path, _)| {
            let within = move |setting: &str| {
                setting
                    .strip_prefix(path.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
            };
            let dropped = e.given.keys().filter(move |k| within(k));
            let given = defaults
                .iter()
                .filter(move |(k, _)| within(k))
                .filter_map(|(k, v)| Some((k.clone(), ExpressionEdit::To(v.as_str()?.into()))));
            dropped
                .map(|k| (k.clone(), ExpressionEdit::Dropped))
                .chain(given)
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

/// Put `edits`, what fields did to formulas, into the formulas `kept`, each
/// kept by `prefix` and its setting's place in the thing they are of: a
/// form's, or what writes settings as typing numbers into them would, as a
/// face of a model turned up does.
pub fn take_kept(
    kept: &mut BTreeMap<String, String>,
    prefix: &str,
    edits: impl IntoIterator<Item = (String, ExpressionEdit)>,
) {
    for (path, edit) in edits {
        let path = format!("{prefix}{path}");
        match edit {
            ExpressionEdit::To(text) => kept.insert(path, text),
            ExpressionEdit::Dropped => kept.remove(&path),
        };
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

/// A form's thing's formulas ([`Form::formulas`]), each by its setting's
/// place in the form's thing.
struct Expressions {
    /// Each setting's, as the form was drawn.
    given: BTreeMap<String, String>,
    /// What the form's fields did to them, to put in once it is drawn.
    edits: Vec<(String, ExpressionEdit)>,
    /// Why any cannot be worked out, what they may read, and what they are
    /// of.
    formulas: Formulas,
    /// Where the form's thing is in the thing whose formulas they are.
    prefix: String,
    /// Whether they are kept under the form's thing's own `expressions`.
    inside: bool,
}

impl Expressions {
    fn new(
        formulas: Formulas,
        given: BTreeMap<String, String>,
        prefix: String,
        inside: bool,
    ) -> Self {
        Self {
            given,
            edits: Vec::new(),
            formulas,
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

impl<T> Form<T> {
    /// The default `layer` is.
    fn layer(&self, layer: Layer) -> &Table {
        match layer {
            Layer::Default => &self.default,
            Layer::Started => self.started.as_deref().unwrap_or(&*self.default),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use camcraft_job::{Operation, StrategySpec};

    fn adaptive() -> Operation {
        Operation::new("rough", StrategySpec::named("adaptive").unwrap())
    }

    /// An adaptive operation's formulas, none faulting, as a job in
    /// millimetres with no variables has them.
    fn formulas() -> Formulas {
        let op = adaptive();
        crate::formulas::of(
            &camcraft_job::Job::default(),
            Vec::new(),
            &op,
            None,
            crate::measure::Measure::Metric,
        )
    }

    /// Which settings may keep a formula: a number of the thing's, not text,
    /// not two at once, not a place in a list of things. A formula a field
    /// kept is put in; a number typed over it takes its place; put back to
    /// the default, the setting has the default's formula again.
    #[test]
    fn an_expression_is_given_and_dropped_with_its_setting() {
        let def = adaptive();
        let mut op = adaptive();
        let mut d = Form::of(&op, &def).formulas(formulas());
        let form = d.form();
        assert!(form.keeps("passes.stepover").is_ok());
        assert!(
            form.keeps("linking.safe_distance").is_ok(),
            "at its default"
        );
        assert!(form.keeps("name").is_err(), "text");
        assert!(
            form.keeps("slope_from,slope_to").is_err(),
            "not this strategy's"
        );
        assert_eq!(
            form.keeps("surfaces.group.0.radial"),
            Err("a place in a list keeps no formula".into())
        );
        assert_eq!(
            Form::of(&op, &def)
                .keeps_none("why")
                .form()
                .keeps("passes.stepover"),
            Err("why".into())
        );
        assert_eq!(form.tries("passes.stepover", "2 * 3"), Ok(Some(6.0)));
        drop(d);

        let stepover = |op: &Operation| {
            op.expressions
                .get("passes.stepover")
                .map(String::as_str)
                .map(str::to_string)
        };
        let mut d = Form::of(&op, &def).formulas(formulas());
        if let Some(e) = d.expressions.as_mut() {
            e.edits.push((
                "passes.stepover".into(),
                ExpressionEdit::To("tool_diameter * 0.2".into()),
            ));
        }
        d.apply(&mut op);
        assert_eq!(stepover(&op).as_deref(), Some("tool_diameter * 0.2"));

        // A number typed over it takes its place.
        let d = Form::of(&op, &def).formulas(formulas());
        op.passes.stepover = 1.25;
        d.apply(&mut op);
        assert_eq!(stepover(&op), None);
        assert_eq!(op.passes.stepover, 1.25);

        // Put back, it is the default's again, expression and all.
        let mut d = Form::of(&op, &def).formulas(formulas());
        d.push("passes.stepover", Layer::Started);
        d.apply(&mut op);
        assert!(stepover(&op).is_some());
        assert_eq!(stepover(&op), stepover(&def));
        assert_eq!(op.passes.stepover, def.passes.stepover);
    }

    /// A group of settings put back to not given takes the formulas of the
    /// settings in it with it: one left would give the group again when the
    /// formulas are next worked out. Another setting's formula stays.
    #[test]
    fn a_group_put_back_takes_its_formulas_with_it() {
        let def = adaptive();
        let mut op = adaptive();
        op.passes.finishing = Some(camcraft_job::Finishing::default());
        for (path, text) in [
            ("passes.finishing.stepover", "tool_diameter * 0.1"),
            ("passes.stepdown", "tool_diameter"),
        ] {
            op.expressions.insert(path.into(), text.into());
        }
        let mut d = Form::of(&op, &def).formulas(formulas());
        d.push("passes.finishing", Layer::Default);
        d.apply(&mut op);
        assert!(op.passes.finishing.is_none());
        assert!(!op.expressions.contains_key("passes.finishing.stepover"));
        assert!(op.expressions.contains_key("passes.stepdown"));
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
        let d = Form::of(&op, &def);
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
        use camcraft_job::{Layout, Tabs};
        let def = Layout::new("board");
        let mut layout = def.clone();
        layout.tabs = Some(Tabs::default());
        let mut started = def.clone();
        started.tabs = Some(Tabs::default());

        let d = Form::of(&layout, &def).started(&started);
        assert!(d.group_changed("tabs"));
        assert!(!d.changed("tabs.width"), "as ticking starts it");

        if let Some(t) = &mut layout.tabs {
            t.width = 9.0;
        }
        let mut d = Form::of(&layout, &def).started(&started);
        assert!(d.changed("tabs.width"));
        d.push("tabs.width", Layer::Started);
        d.apply(&mut layout);
        assert_eq!(
            layout.tabs,
            Some(Tabs::default()),
            "the width back, the tabs kept"
        );

        let mut d = Form::of(&layout, &def).started(&started);
        d.push("tabs", Layer::Default);
        d.apply(&mut layout);
        assert_eq!(layout.tabs, None);
    }

    /// A place in a list is a setting of its own: changed on its own, and
    /// put back on its own.
    #[test]
    fn a_place_in_a_list_goes_back() {
        use camcraft_job::{FixedBox, StockSpec};
        let def = StockSpec::FixedBox(FixedBox::centred([100.0, 60.0, 20.0]));
        let mut spec = StockSpec::FixedBox(FixedBox::centred([120.0, 60.0, 25.0]));
        let mut d = Form::of(&spec, &def);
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
        let mut d = Form::of(&op, &def);
        assert!(d.changed("slope_to"), "{:?}", d.now);
        d.push("slope_to", Layer::Started);
        d.apply(&mut op);
        assert_eq!(op.strategy, def.strategy);
    }
}
