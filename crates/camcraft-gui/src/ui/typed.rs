//! The row of a form a field is drawn in: what names its fields, so the
//! keyboard stays with each as rows come and go around it; the setting a
//! field alone in it edits, and the form's formulas ([`Given`]); where the
//! words go that say why what was typed is refused; and what its fields did
//! to their settings' formulas, for the form to put in once it is drawn.
//!
//! A row opens with [`row`] and closes when what it draws is drawn. A field
//! names the setting it edits itself ([`crate::ui::field::Number::setting`]);
//! one that names none edits the row's.

use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui;

use crate::ui::field::formula::Given;

/// What a field did to its setting's formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpressionEdit {
    /// Worked out from this, now.
    To(String),
    /// No longer worked out: the number it last came to stays.
    Dropped,
}

/// What a row is, given as it opens ([`row`]).
#[derive(Clone, Default)]
pub struct Opens {
    /// What names it among the rows of its form: its setting, or its label.
    pub key: Option<egui::Id>,
    /// Whether the row draws, under itself, why what was typed into one of
    /// its fields is refused; a field in one that does not says it itself.
    pub lines: bool,
    /// The setting it edits: a field in it that names none edits it.
    pub setting: Option<String>,
    /// The form it is of, where the form knows its settings' formulas, or
    /// why they keep none.
    pub form: Option<Rc<Given>>,
}

/// The row being drawn: see [`row`].
#[derive(Default)]
struct Row {
    /// Whether a row is being drawn.
    open: bool,
    /// What it is.
    opens: Opens,
    /// How many number fields it has drawn so far: what names one that
    /// names no setting.
    fields: usize,
    /// How many text fields it has drawn so far.
    texts: usize,
    /// What its fields did to their settings' formulas.
    taken: Vec<(String, ExpressionEdit)>,
    /// The settings its fields asked to go back to their defaults.
    resets: Vec<String>,
    /// Why what was typed into its fields is refused, a line each.
    lines: Vec<String>,
    /// What it is called, as its label says it: to name it in the job's
    /// log, where what was typed into a field of it taken away is refused.
    label: String,
    /// Where a field of it keeping a formula is, whose own hover, the
    /// formula, is shown in place of the row's help.
    own_hover: Vec<egui::Rect>,
}

thread_local! {
    /// The row being drawn: the app draws on one thread.
    static ROW: RefCell<Row> = RefCell::new(Row::default());
}

/// What a row's fields did while it was drawn ([`row`]).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Drawn {
    /// What they did to their settings' formulas, by setting.
    pub taken: Vec<(String, ExpressionEdit)>,
    /// The settings asked to go back to their defaults.
    pub resets: Vec<String>,
}

/// Draw a row's fields with `add`, as `opens` says the row is, and say what
/// they did to their settings' formulas.
pub fn row<R>(opens: Opens, add: impl FnOnce() -> R) -> (R, Drawn) {
    let open = Row {
        open: true,
        opens,
        ..Row::default()
    };
    let outer = ROW.with(|r| std::mem::replace(&mut *r.borrow_mut(), open));
    let out = add();
    let inner = ROW.with(|r| std::mem::replace(&mut *r.borrow_mut(), outer));
    (
        out,
        Drawn {
            taken: inner.taken,
            resets: inner.resets,
        },
    )
}

/// What `add` draws edits `setting`: a choice or a name drawn outside a
/// form's rows, which keeps no formula, so nothing of its row is kept.
pub fn named<R>(setting: &str, add: impl FnOnce() -> R) -> R {
    let opens = Opens {
        key: Some(egui::Id::new(("setting", setting))),
        lines: false,
        setting: Some(setting.to_string()),
        form: None,
    };
    row(opens, add).0
}

/// Whether a row is being drawn.
pub fn is_open() -> bool {
    ROW.with(|r| r.borrow().open)
}

/// Where a field is, made in the row being drawn ([`field_made`]).
#[derive(Clone)]
pub struct Place {
    /// Its place among the row's fields: what names it where it names no
    /// setting.
    pub k: usize,
    /// What names the row, where one names it.
    pub key: Option<egui::Id>,
    /// Whether its row says why what was typed into it is refused.
    pub lines: bool,
    /// The row's setting.
    pub setting: Option<String>,
    /// The row's form.
    pub form: Option<Rc<Given>>,
}

/// A number field is being made: its place in the row being drawn.
pub fn field_made() -> Place {
    ROW.with(|r| {
        let mut r = r.borrow_mut();
        let k = r.fields;
        r.fields += 1;
        let open = r.open;
        Place {
            k,
            key: r.opens.key.filter(|_| open),
            lines: open && r.opens.lines,
            setting: r.opens.setting.clone().filter(|_| open),
            form: r.opens.form.clone().filter(|_| open),
        }
    })
}

/// What the row being drawn is called, where one is being drawn and has a
/// label.
pub fn row_label() -> Option<String> {
    ROW.with(|r| {
        let r = r.borrow();
        (r.open && !r.label.is_empty()).then(|| r.label.clone())
    })
}

/// The row being drawn is called `label`, as its label says.
pub fn label_row(label: &str) {
    ROW.with(|r| {
        let mut r = r.borrow_mut();
        if r.open {
            label.clone_into(&mut r.label);
        }
    });
}

/// A text field is being made: what names the row being drawn, where one
/// does, its place among the row's text fields, and whether the row says
/// under itself why what was typed is refused.
pub fn text_made() -> (Option<egui::Id>, usize, bool) {
    ROW.with(|r| {
        let mut r = r.borrow_mut();
        let k = r.texts;
        r.texts += 1;
        (r.opens.key.filter(|_| r.open), k, r.open && r.opens.lines)
    })
}

/// A field of the row being drawn kept a formula for `setting`, or ended
/// its formula: for the form to put in once it is drawn.
pub fn taken(setting: &str, edit: ExpressionEdit) {
    ROW.with(|r| {
        let mut r = r.borrow_mut();
        if r.open {
            for s in setting.split(',').map(str::trim) {
                r.taken.push((s.to_string(), edit.clone()));
            }
        }
    });
}

/// A field of the row being drawn asked for `setting` to go back to its
/// default.
pub fn reset(setting: &str) {
    ROW.with(|r| {
        let mut r = r.borrow_mut();
        if r.open {
            r.resets.push(setting.to_string());
        }
    });
}

/// Say under the row being drawn why what was typed into one of its fields
/// is refused.
pub fn refused(line: String) {
    ROW.with(|r| r.borrow_mut().lines.push(line));
}

/// The lines saying why what was typed is refused, given so far in the row
/// being drawn, to draw under it.
pub fn take_lines() -> Vec<String> {
    ROW.with(|r| std::mem::take(&mut r.borrow_mut().lines))
}

/// A field of the row being drawn at `rect` shows its own hover, its
/// formula: the row's help is not shown over it.
pub fn own_hover(rect: egui::Rect) {
    ROW.with(|r| {
        let mut r = r.borrow_mut();
        if r.open {
            r.own_hover.push(rect);
        }
    });
}

/// Where the fields of the row being drawn show their own hover.
pub fn take_own_hover() -> Vec<egui::Rect> {
    ROW.with(|r| std::mem::take(&mut r.borrow_mut().own_hover))
}

thread_local! {
    /// Why a field drawn now outside any form that knows its formulas keeps
    /// none ([`without_formulas`]).
    static NONE: RefCell<Option<&'static str>> = const { RefCell::new(None) };
}

/// Draw `add`'s fields saying, of a formula typed into one, that it cannot
/// be kept because `why`: "a tool is in the library, which has no
/// variables".
pub fn without_formulas<R>(why: &'static str, add: impl FnOnce() -> R) -> R {
    let was = NONE.with(|n| n.replace(Some(why)));
    let out = add();
    NONE.with(|n| n.replace(was));
    out
}

/// Why a field outside any form that knows its formulas keeps none.
pub fn why_none() -> &'static str {
    NONE.with(|n| n.borrow().unwrap_or("this field keeps no formula"))
}

#[cfg(test)]
thread_local! {
    /// Every number field drawn, as the setting of the row it is in, the
    /// setting it edits, and why it may keep no formula where it may not:
    /// a test's record that every field of a job's panels names a setting
    /// that keeps formulas, or says why it cannot.
    pub static FIELDS: RefCell<Vec<Field>> = const { RefCell::new(Vec::new()) };
}

/// A number field drawn ([`FIELDS`]). What it says is read by the tests
/// that draw panels, which need the `ui-snapshots` feature.
#[cfg(test)]
#[cfg_attr(not(feature = "ui-snapshots"), allow(dead_code))]
#[derive(Debug, Clone, Default)]
pub struct Field {
    /// The setting of the row it is in.
    pub row: Option<String>,
    /// The setting it edits, as its form names it.
    pub setting: Option<String>,
    /// Where its form's thing is in the thing that keeps its formulas
    /// (`transform.`): the setting's place there is this and the setting.
    pub prefix: String,
    /// The type of the thing its form edits, where it is in a form.
    pub of: &'static str,
    /// Why it may keep no formula, where it may not.
    pub why_not: Option<String>,
    /// Its least and most, in what its value is kept in, each with whether
    /// the end itself is out.
    pub least: Option<(f64, bool)>,
    pub most: Option<(f64, bool)>,
    /// It holds a whole number.
    pub whole: bool,
    /// It is worked out from another setting.
    pub derived: bool,
}

/// The kinds of input there are, each one of `ui::field`'s: what a test
/// holds every control that takes a value to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// [`crate::ui::field::Number`].
    Number,
    /// [`crate::ui::field::text`].
    Text,
    /// [`crate::ui::field::choice::Select`].
    Select,
    /// One of a [`crate::ui::field::choice::segmented`]'s choices.
    Segmented,
    /// [`crate::ui::field::choice::toggle`].
    Toggle,
    /// What gives or takes away a value that may be left out
    /// ([`crate::ui::field::choice::optional`]).
    LeftOut,
    /// A button that opens one of the app's windows, lit while it is open
    /// ([`crate::properties::window_button`]): no value of the job, so it
    /// names no setting.
    Window,
}

#[cfg(test)]
thread_local! {
    /// Every input drawn, by kind, the id it answers to and the setting of
    /// the row it is in: a test's record that every control taking a value
    /// is one of `ui::field`'s, and in a job's panels names its setting.
    pub static INPUTS: RefCell<Vec<(Input, egui::Id, Option<String>)>> =
        const { RefCell::new(Vec::new()) };
}

/// Note an input drawn, `id` the one it answers to, for the tests ([`INPUTS`]); outside
/// them, nothing.
#[cfg_attr(not(test), allow(unused_variables))]
pub fn note_input(kind: Input, id: egui::Id) {
    #[cfg(test)]
    {
        let row = ROW.with(|r| {
            let r = r.borrow();
            r.opens.setting.clone().filter(|_| r.open)
        });
        INPUTS.with(|i| i.borrow_mut().push((kind, id, row)));
    }
}

/// Note a number field drawn, for the tests ([`FIELDS`]): `field`, its row
/// filled in.
#[cfg(test)]
pub fn note_field(mut field: Field) {
    field.row = ROW.with(|r| {
        let r = r.borrow();
        r.opens.setting.clone().filter(|_| r.open)
    });
    FIELDS.with(|f| f.borrow_mut().push(field));
}
