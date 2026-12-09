//! The row of a form a number field is drawn in: what names the field, so
//! its keyboard stays with it as rows come and go around it; where the
//! words go that say why what was typed into it is refused; and where a
//! formula typed into it goes.
//!
//! A row opens with [`row`] and closes when what it draws is drawn. Each
//! field made in it ([`crate::ui::field::number`]) takes its place
//! ([`field_made`]); what reads a name it hands here ([`hand_formula`]),
//! for the row to keep as its setting's where that setting may have one
//! ([`crate::ui::defaults::Defaults`]).

use std::cell::RefCell;

use eframe::egui;

/// What a row is, given as it opens ([`row`]).
#[derive(Debug, Clone, Default)]
pub struct Opens {
    /// What names it among the rows of its form: its setting, or its label.
    pub key: Option<egui::Id>,
    /// Whether the row draws, under itself, why what was typed into one of
    /// its fields is refused; a field in one that does not says it itself.
    pub lines: bool,
    /// Whether a formula typed into one of its fields is taken, for the
    /// row's own to keep or refuse once it is drawn.
    pub formulas: bool,
    /// The places of its fields whose settings keep a formula now.
    pub with_formula: Vec<usize>,
}

/// The number fields drawn in the row being drawn, and the formulas typed
/// into them: see [`row`].
#[derive(Default)]
struct Row {
    /// Whether a row is being drawn.
    open: bool,
    /// What it is.
    opens: Opens,
    /// How many number fields it has drawn so far, and what names each.
    ids: Vec<egui::Id>,
    /// Each formula typed, by the place of its field in the row.
    typed: Vec<(usize, String)>,
    /// Why what was typed into its fields is refused, a line each.
    lines: Vec<String>,
    /// How many text fields it has drawn so far.
    texts: usize,
    /// What it is called, as its label says it: to name it in the job's
    /// log, where what was typed into a field of it taken away is refused.
    label: String,
}

thread_local! {
    /// The row being drawn: the app draws on one thread.
    static ROW: RefCell<Row> = RefCell::new(Row::default());
}

/// What a row's number fields did while it was drawn ([`row`]).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Drawn {
    /// How many number fields it drew.
    pub fields: usize,
    /// What names each, by its place.
    pub ids: Vec<egui::Id>,
    /// Each formula typed into one, by the field's place in the row.
    pub typed: Vec<(usize, String)>,
}

/// Draw a row's fields with `add`, as `opens` says the row is, and say how
/// many number fields it drew and what formulas were typed into them.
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
            fields: inner.ids.len(),
            ids: inner.ids,
            typed: inner.typed,
        },
    )
}

/// Whether a row is being drawn.
pub fn is_open() -> bool {
    ROW.with(|r| r.borrow().open)
}

/// How many number fields the row being drawn has drawn so far.
pub fn fields_so_far() -> usize {
    ROW.with(|r| r.borrow().ids.len())
}

/// Where a field is, made in the row being drawn ([`field_made`]).
#[derive(Debug, Clone, Copy)]
pub struct Place {
    /// Its place in the row.
    pub k: usize,
    /// What names the row, where one names it.
    pub key: Option<egui::Id>,
    /// Whether a formula typed into it is taken.
    pub formulas: bool,
    /// Whether its row says why what was typed into it is refused.
    pub lines: bool,
    /// Whether its setting keeps a formula now.
    pub with_formula: bool,
}

/// A number field is being made: its place in the row being drawn.
pub fn field_made() -> Place {
    ROW.with(|r| {
        let r = r.borrow();
        let k = r.ids.len();
        #[cfg(test)]
        if !(r.open && r.opens.formulas) {
            OUTSIDE.with(|o| *o.borrow_mut() += 1);
        }
        Place {
            k,
            key: r.opens.key.filter(|_| r.open),
            formulas: r.open && r.opens.formulas,
            lines: r.open && r.opens.lines,
            with_formula: r.open && r.opens.with_formula.contains(&k),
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
/// under itself why what was typed is refused. Text fields take no place
/// among the row's number fields, whose places name their settings.
pub fn text_made() -> (Option<egui::Id>, usize, bool) {
    ROW.with(|r| {
        let mut r = r.borrow_mut();
        let k = r.texts;
        r.texts += 1;
        (r.opens.key.filter(|_| r.open), k, r.open && r.opens.lines)
    })
}

/// The field at the next place of the row being drawn is named `id`.
pub fn field_named(id: egui::Id) {
    ROW.with(|r| {
        let mut r = r.borrow_mut();
        if r.open {
            r.ids.push(id);
        }
    });
}

/// Hand `text`, a formula typed into the field at place `k`, to the row
/// being drawn.
pub fn hand_formula(k: usize, text: String) {
    ROW.with(|r| {
        let mut r = r.borrow_mut();
        if r.open && !r.typed.iter().any(|(at, t)| *at == k && *t == text) {
            r.typed.push((k, text));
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

#[cfg(test)]
thread_local! {
    /// How many number fields were made outside any row of a form that
    /// says what setting they edit (one that takes formulas): a test's
    /// record that no field of a panel whose settings may keep formulas is
    /// left unable to keep one.
    pub static OUTSIDE: RefCell<usize> = const { RefCell::new(0) };
}
