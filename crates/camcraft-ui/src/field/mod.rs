//! The one number field every number in the app is typed into, written on
//! egui's text edit, with one way of going: at rest; typed into; then what
//! was typed taken, refused, or put back.
//!
//! - **At rest** it shows its value right-aligned in mono, at most its
//!   places, its unit after it in the quiet colour, inside its frame. It is
//!   as wide typed into as at rest, and fields down a form's column are
//!   one width ([`WIDTH`]).
//! - **Typed into** (a click, or Tab), it holds the value to all its places
//!   ([`show::to_edit`]), all of it selected; a second click places the
//!   cursor. Its unit stays shown, quiet, at its end.
//! - What is typed is **taken** on Enter, which keeps the keyboard in the
//!   field with all of it selected, or on leaving it: Tab, Shift+Tab, a
//!   click elsewhere. Nothing is taken at a key. Text not changed takes
//!   nothing, so tabbing through a form changes nothing in it.
//! - **Escape** puts back what the field held; pressed again, or with
//!   nothing typed, it leaves the field.
//! - A number may be typed with its unit: any length unit in a length's
//!   field, a feed's in a feed's, `°` or `deg` in an angle's, `%` in a
//!   percentage's ([`read::Kind`]), each converted to what the field shows.
//!   A plain number's decimal comma is read as a point.
//! - What is no number, a unit of another kind than the field's, a value
//!   out of range or a fraction in a count is **refused**: the text stays,
//!   the frame turns to the error colour with a notch in its corner, and a
//!   line says why and what still holds ("must be at most 100 mm; still
//!   6 mm"). The value keeps its last good number; nothing is clamped,
//!   typed or shown. A value already out of range shows marked, and
//!   drawing it does not touch it.
//! - **Up and Down** step by the field's step from the exact value, ten
//!   steps with Shift, a tenth with Alt, and stop at its range. The wheel
//!   does nothing.
//! - **Dragging** is deliberate: a press that moves less than a few points
//!   is a click. A drag steps by the field's step from the exact value,
//!   a tenth with Shift, is shown as it goes and taken once when let go;
//!   Escape while dragging puts it back.
//! - A field may be **typed only** ([`Number::typed_only`]): it does not
//!   drag, Up and Down do nothing and it has no arrows, for a number whose
//!   every value on the way would do something.
//! - A field names the setting it edits ([`Number::setting`]), or, alone
//!   in its row, edits the row's ([`crate::typed`]); it is named by
//!   it, so the keyboard stays in it as rows and buttons come and go around
//!   it.
//!
//! In a form of a thing that keeps formulas, any field may keep one for its
//! setting ([`formula`]):
//!
//! - **At rest** a field keeping a formula shows what it comes to, with an
//!   ƒ before it; hovered, the formula and what each name it reads comes
//!   to. It does not drag. One that cannot be worked out shows the number it
//!   last came to, marked as refused text is, and why.
//! - **Typed into**, it holds the formula's own text. While a formula is
//!   typed (the field had one, or what is typed reads a name) it opens over
//!   the form as wide as the panel has room for, the rows around it left
//!   where they are, and under it are listed the names it may read as they
//!   are typed, what it comes to now, and what a number without a unit is.
//! - Nothing of it reaches the job until it is **taken**: plain arithmetic
//!   is its number; a formula that reads a name is kept where it can be
//!   worked out; one that cannot be read, reads a name that is no variable
//!   (with **Make it…** where that is the only trouble), or is typed where
//!   no formula may be kept, is refused, and says why.
//! - Its **menu** (a right-click, Shift+F10, or a click on its ƒ) makes a
//!   variable of its value, puts a variable in it, ends its formula, puts it
//!   back to its default, or leaves it out.
//!
//! [`look`] draws each state from the palette alone.

pub mod choice;
pub mod formula;
pub mod look;
pub mod pending;
pub mod read;
pub mod show;
mod text;

pub use text::{checked, filter, text};
#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;

use std::ops::RangeInclusive;
use std::rc::Rc;

use eframe::egui;

use camcraft_job::LengthUnit;
use camcraft_job::entries::{End, Range};
use camcraft_job::expr::Expr;
use camcraft_job::quantity::Quantity;

use crate::typed::{self, ExpressionEdit};
use crate::{theme, widgets};
use read::{Kind, Read};

pub use look::paint_focus_ring;

/// How wide a field is at the least: so fields down a form's column are one
/// width, the longest units and a whole number's arrows in it.
pub const WIDTH: f32 = 160.0;

/// How many digits a field has room for at the least, where fields stand
/// side by side ([`narrow`]).
const DIGITS: usize = 6;

/// The value's text size, as `Input.jsx` gives it.
const VALUE_TEXT: f32 = 13.0;

/// The unit's and the prefix's, as `Input.jsx` gives them.
const UNIT_TEXT: f32 = theme::TEXT_SM;

/// Points a drag goes for each step.
const DRAG_STEP: f32 = 4.0;

/// Points the pointer may move between press and release, and still click:
/// egui's own distance for a click.
const CLICK_SLOP: f32 = 6.0;

/// The keys a field being typed into keeps: Escape and the arrows; Tab
/// goes on to the next.
const KEYS: egui::EventFilter = egui::EventFilter {
    tab: false,
    horizontal_arrows: true,
    vertical_arrows: true,
    escape: true,
};

/// An end of a field's range.
#[derive(Debug, Clone, Copy)]
struct Bound {
    at: f64,
    /// The end itself is out.
    open: bool,
}

impl Bound {
    /// Whether this, as an end on the side of `inward` from `was`, holds a
    /// field closer than `was` does: further in, or as far and open where
    /// `was` is not.
    fn narrows(self, was: Bound, inward: std::cmp::Ordering) -> bool {
        match self.at.partial_cmp(&was.at) {
            Some(std::cmp::Ordering::Equal) => self.open && !was.open,
            o => o == Some(inward),
        }
    }
}

/// A number field ([`number`]).
#[must_use = "add it to a Ui: `ui.add(field::number(&mut v))`"]
pub struct Number<'a> {
    get_set: Box<dyn 'a + FnMut(Option<f64>) -> f64>,
    integral: bool,
    least: Option<Bound>,
    most: Option<Bound>,
    step: f64,
    prefix: String,
    unit: String,
    decimals: usize,
    scale: f64,
    /// Its last places are noise: a unit's conversion's, or the arithmetic
    /// that worked it out.
    noisy: bool,
    /// The kind of unit that may be typed after a number.
    takes: Option<Kind>,
    /// A length's: its places are Settings', in this unit ([`show::input`]).
    input_places: Option<LengthUnit>,
    /// The step and the places were asked for, and stand over the
    /// quantity's.
    step_given: bool,
    decimals_given: bool,
    /// The setting it edits, as its form names it.
    setting: Option<String>,
    /// It is worked out from another setting ([`Number::worked_out`]).
    derived: bool,
    /// It changes only as typed and taken ([`Number::typed_only`]).
    typed_only: bool,
    /// What it is named, wherever it is ([`Number::id`]).
    id: Option<egui::Id>,
    id_salt: Option<egui::Id>,
}

/// A field for `value`, as the module says.
pub fn number<N: egui::emath::Numeric>(value: &mut N) -> Number<'_> {
    let whole = N::INTEGRAL;
    let bound = |v: N| {
        Some(Bound {
            at: v.to_f64(),
            open: false,
        })
    };
    Number {
        get_set: Box::new(move |v| {
            if let Some(v) = v {
                *value = N::from_f64(v);
            }
            value.to_f64()
        }),
        integral: whole,
        least: if whole { bound(N::MIN) } else { None },
        most: if whole { bound(N::MAX) } else { None },
        step: 1.0,
        prefix: String::new(),
        unit: String::new(),
        decimals: if whole { 0 } else { 3 },
        scale: 1.0,
        noisy: false,
        takes: None,
        input_places: None,
        step_given: false,
        decimals_given: false,
        setting: None,
        derived: false,
        typed_only: false,
        id: None,
        id_salt: None,
    }
}

impl Number<'_> {
    /// No less than the range's start nor more than its end.
    pub fn range<N: egui::emath::Numeric>(mut self, range: RangeInclusive<N>) -> Self {
        self.least = Some(Bound {
            at: range.start().to_f64(),
            open: false,
        });
        self.most = Some(Bound {
            at: range.end().to_f64(),
            open: false,
        });
        self
    }

    /// Held to `range`, the job's rule for the setting it edits: an operation's
    /// entry's ([`camcraft_job::entries`]), or a model's, a stock's, a
    /// tool's or a machine's as [`camcraft_job::limits`] declares it.
    /// What is typed outside it is refused, in words that give its ends in
    /// the field's own unit. An end the job leaves free adds nothing.
    pub fn within(self, range: Range) -> Self {
        let bound = |end: End| match end {
            End::Free => None,
            End::Past(at) => Some(Bound { at, open: true }),
            End::At(at) => Some(Bound { at, open: false }),
        };
        let (least, most) = (bound(range.least), bound(range.most));
        let this = match least {
            Some(b) => self.above(b),
            None => self,
        };
        match most {
            Some(b) => this.below(b),
            None => this,
        }
    }

    /// No more than `most`, besides its range: a setting the job's check holds
    /// against another, as a bull nose's corner against its radius.
    pub fn at_most(self, most: f64) -> Self {
        self.below(Bound {
            at: most,
            open: false,
        })
    }

    /// No less than `least`, besides its range.
    pub fn at_least(self, least: f64) -> Self {
        self.above(Bound {
            at: least,
            open: false,
        })
    }

    /// More than `least`, which is itself out, besides its range.
    pub fn more_than(self, least: f64) -> Self {
        self.above(Bound {
            at: least,
            open: true,
        })
    }

    /// Less than `most`, which is itself out, besides its range.
    pub fn less_than(self, most: f64) -> Self {
        self.below(Bound {
            at: most,
            open: true,
        })
    }

    /// Held above `b` too: whichever of it and the least it has is the
    /// higher, so a bound beside its range only narrows it.
    fn above(mut self, b: Bound) -> Self {
        let higher = match self.least {
            Some(was) => b.narrows(was, std::cmp::Ordering::Greater),
            None => true,
        };
        if higher && !b.at.is_nan() {
            self.least = Some(b);
        }
        self
    }

    /// Held below `b` too, as [`Number::above`].
    fn below(mut self, b: Bound) -> Self {
        let lower = match self.most {
            Some(was) => b.narrows(was, std::cmp::Ordering::Less),
            None => true,
        };
        if lower && !b.at.is_nan() {
            self.most = Some(b);
        }
        self
    }

    /// What Up and Down, and each few points of a drag, add or take, in
    /// what the value is kept in.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self.step_given = true;
        self
    }

    /// Words before the value, inside the frame: `X`, `Ø`, `up to`.
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = prefix.into().trim().to_string();
        self
    }

    /// The unit after the value, inside the frame: `mm`, `°`, `rev/min`.
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into().trim().to_string();
        self
    }

    /// The most places shown at rest: for the field's own tests, every field
    /// of the app showing its quantity's ([`show::way`]).
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self.decimals_given = true;
        self.input_places = None;
        self
    }

    /// How much of what the value is kept in is one of what is shown: a
    /// length kept in millimetres and shown in inches, 25.4. Range and step
    /// are in what it is kept in.
    pub fn scale(mut self, scale: f64) -> Self {
        self.scale = scale;
        self.noisy |= scale.to_bits() != 1.0_f64.to_bits();
        self
    }

    /// The value is worked out from others, as a surface speed is from a
    /// spindle speed, so its last places are the arithmetic's: it is given
    /// to edit to twelve figures.
    ///
    /// It keeps no formula: one goes in what it is worked out from.
    pub fn worked_out(mut self) -> Self {
        self.noisy = true;
        self.derived = true;
        self
    }

    /// The value is a `q`, shown as [`show::way`] has it where lengths are
    /// in `unit`: its unit, its scale, the unit that may be typed after a
    /// number, and its step and places where the field asks for none of its
    /// own. A length's places are Settings'.
    pub fn quantity(mut self, q: Quantity, unit: LengthUnit) -> Self {
        let way = show::way(q, unit, show::Input::default());
        self = self.scale(way.per).unit(way.unit);
        self.takes = way.typed;
        if !self.step_given {
            self.step = way.step;
        }
        if !self.decimals_given {
            self.decimals = way.decimals;
            self.input_places = (q == Quantity::Length).then_some(unit);
        }
        self
    }

    /// The value is a `q` shown the same in millimetres and inches: an
    /// angle, a percentage, a spindle speed, a time, a ratio, a power.
    pub fn of(self, q: Quantity) -> Self {
        self.quantity(q, LengthUnit::Mm)
    }

    /// It edits the setting at `path`, as its form names it
    /// (`origin.offset.0`), where that is not its row's: it is named by it,
    /// and may keep a formula for it. Several named with commas share one
    /// formula, as a scale kept even does.
    pub fn setting(mut self, path: impl Into<String>) -> Self {
        self.setting = Some(path.into());
        self
    }

    /// Its value changes only as one is typed and taken, by Enter or by
    /// leaving the field: not by a drag, by Up and Down or by arrows of its
    /// own, each of which writes every value on the way. For a number that
    /// says which of several things this is, as a tool's T number does, where
    /// a value passed on the way does something to another of them.
    pub fn typed_only(mut self) -> Self {
        self.typed_only = true;
        self
    }

    /// Named `id` wherever it is drawn, and not by its setting: for a field
    /// whose setting and row change with its value, as a tool's in a
    /// machine's tool table do, so that the keyboard stays in it.
    pub fn id(mut self, id: egui::Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Named by `salt` among the widgets of its `Ui`, where it is not in a
    /// row of a form that names it. Only the tests name a field so today.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id_salt = Some(egui::Id::new(salt));
        self
    }
}

/// What typing into a field came to.
enum Outcome {
    /// This value, kept.
    Took(f64),
    /// A formula, kept: what it comes to, where it can be worked out now.
    Formula(String, Option<f64>),
    /// Nothing, and why; and the one name it reads that is no variable,
    /// for a button to make it.
    Refused(String, Option<String>),
}

/// What a field knows of its setting and its formula.
struct Fx {
    /// The setting it edits: its own, or its row's.
    setting: Option<String>,
    /// What its form gives it.
    form: Option<Rc<formula::Given>>,
    /// What the setting measures where it may keep a formula, or why not.
    keeps: Result<Quantity, String>,
    /// Its formula now.
    formula: Option<String>,
    /// Why its formula cannot be worked out, where it cannot.
    fault: Option<String>,
    /// Asked to leave out, where it may be left out.
    leave_out: Option<egui::Id>,
}

/// Why a field worked out from another setting keeps no formula.
pub const DERIVED: &str = "it is worked out from another setting, which may keep a formula";

impl Fx {
    /// What the field naming `own` setting, or none, at `place` knows.
    fn of(ui: &egui::Ui, own: Option<&str>, derived: bool, place: &typed::Place) -> Self {
        let setting = own.map(str::to_string).or_else(|| place.setting.clone());
        let form = place.form.clone();
        let keeps = match (&form, &setting) {
            _ if derived => Err(DERIVED.to_string()),
            (Some(f), Some(s)) => f.keeps(s),
            _ => Err(typed::why_none().to_string()),
        };
        let (formula, fault) = match (&form, &setting) {
            (Some(f), Some(s)) if keeps.is_ok() => (
                f.formula(s).map(str::to_string),
                f.fault(s).map(str::to_string),
            ),
            _ => (None, None),
        };
        let leave_out = ui.data(|d| d.get_temp::<Option<egui::Id>>(leave_out_id()).flatten());
        Self {
            setting,
            form,
            keeps,
            formula,
            fault,
            leave_out,
        }
    }

    /// What a formula of it may read, where it may keep one.
    fn reads(&self) -> Option<&Rc<formula::Reads>> {
        self.keeps.as_ref().ok()?;
        self.form.as_ref().map(|f| f.reads())
    }
}

impl Number<'_> {
    /// `kept` as shown at rest.
    fn rest_text(&self, kept: f64) -> String {
        show::at_rest(kept / self.scale, self.decimals)
    }

    /// `kept` to edit.
    fn edit_text(&self, kept: f64) -> String {
        show::to_edit(kept / self.scale, self.noisy)
    }

    /// What the field holds to edit: its formula where it has one, else its
    /// value, `kept`, to all its places.
    fn start_text(&self, fx: &Fx, kept: f64) -> String {
        fx.formula.clone().unwrap_or_else(|| self.edit_text(kept))
    }

    /// `text`, a number, with the field's unit after it.
    fn with_unit(&self, text: &str) -> String {
        match self.unit.chars().next() {
            None => text.to_string(),
            Some(c) if c.is_alphanumeric() => format!("{text} {}", self.unit),
            Some(_) => format!("{text}{}", self.unit),
        }
    }

    /// `kept` in words, with its unit, to a little more than shown at rest.
    fn words(&self, kept: f64) -> String {
        let places = if self.integral { 0 } else { self.decimals + 2 };
        self.with_unit(&show::at_rest(kept / self.scale, places))
    }

    /// Why `kept` cannot be this field's value, if it cannot.
    fn wrong(&self, kept: f64) -> Option<String> {
        if self.integral && kept.fract() != 0.0 {
            return Some("must be a whole number".into());
        }
        if let Some(b) = self.least
            && (kept < b.at || (b.open && kept <= b.at))
        {
            let how = if b.open { "more than" } else { "at least" };
            return Some(format!("must be {how} {}", self.words(b.at)));
        }
        if let Some(b) = self.most
            && (kept > b.at || (b.open && kept >= b.at))
        {
            let how = if b.open { "less than" } else { "at most" };
            return Some(format!("must be {how} {}", self.words(b.at)));
        }
        None
    }

    /// What `text` is, as this field's value where it is a number.
    fn kept_of(&self, text: &str) -> Result<f64, Read> {
        match read::read(text, self.scale) {
            Read::Shown(v) => Ok(v * self.scale),
            Read::Length(a) if self.takes == Some(Kind::Length) => {
                a.for_setting(true, self.scale).map_err(Read::Refused)
            }
            Read::Length(_) => Err(Read::Refused(Kind::Length.not_here())),
            Read::Unit(kind, v) if self.takes == Some(kind) => Ok(v),
            Read::Unit(kind, _) => Err(Read::Refused(kind.not_here())),
            other => Err(other),
        }
    }

    /// Why `text`, which is no number, is refused: where it reads a name in
    /// a field that may keep a formula, where the formula goes wrong.
    fn not_a_number(text: &str, why: &str, fx: &Fx) -> String {
        if fx.keeps.is_ok()
            && formula::reads_a_name(text)
            && let Err(e) = Expr::parse(&read::as_written(text))
        {
            return e.to_string();
        }
        why.to_string()
    }

    /// What typing `text` into the field comes to, with `fx` what it knows
    /// of its setting's formula.
    fn attempt(&self, text: &str, fx: &Fx) -> Outcome {
        match self.kept_of(text) {
            Ok(v) => match self.wrong(v) {
                Some(why) => Outcome::Refused(why, None),
                None => Outcome::Took(v),
            },
            Err(Read::Formula(f)) => self.attempt_formula(f, fx),
            Err(Read::Refused(why)) => Outcome::Refused(Self::not_a_number(text, why, fx), None),
            Err(Read::Shown(_) | Read::Length(_) | Read::Unit(..)) => {
                Outcome::Refused("not a number".into(), None)
            }
        }
    }

    /// What formula `f` typed into the field comes to: kept where it can be
    /// worked out and its value is one the field takes; refused where it
    /// cannot keep one, reads a name that is no variable, or cannot be
    /// worked out.
    fn attempt_formula(&self, f: String, fx: &Fx) -> Outcome {
        let (Some(setting), Some(form)) = (&fx.setting, &fx.form) else {
            return Outcome::Refused(typed::why_none().into(), None);
        };
        if let Err(why) = &fx.keeps {
            return Outcome::Refused(why.clone(), None);
        }
        let unknown = formula::unknown(&f, form.reads());
        if !unknown.is_empty() {
            let one = match unknown.as_slice() {
                [one] => Some(one.clone()),
                _ => None,
            };
            return Outcome::Refused(formula::no_such(&unknown), one);
        }
        match form.tries(setting, &f) {
            Ok(Some(v)) => match self.wrong(v) {
                Some(why) => {
                    Outcome::Refused(format!("it comes to {}, which {why}", self.words(v)), None)
                }
                None => Outcome::Formula(f, Some(v)),
            },
            Ok(None) => Outcome::Formula(f, None),
            Err(why) => Outcome::Refused(why, None),
        }
    }

    /// What `text` comes to now, as it is typed into the open field.
    fn live(&self, text: &str, fx: &Fx) -> formula::Live {
        use formula::Live;
        match self.attempt(text, fx) {
            Outcome::Took(v) | Outcome::Formula(_, Some(v)) => Live::Comes(self.words(v)),
            Outcome::Formula(_, None) => Live::Waits("it waits for a tool to be chosen".into()),
            Outcome::Refused(why, _) => Live::Cannot(why),
        }
    }

    /// Take what is typed into `e`, where it was changed: the value set, a
    /// formula kept for the setting, or the text refused. Whether the value
    /// was set.
    fn take(&mut self, e: &mut Edit, fx: &Fx) -> bool {
        if e.text == e.from {
            return false;
        }
        let value = (self.get_set)(None);
        match self.attempt(&e.text, fx) {
            Outcome::Took(v) => {
                (self.get_set)(Some(v));
                // A number typed over a formula ends it.
                if let (Some(_), Some(setting)) = (&fx.formula, &fx.setting) {
                    typed::taken(setting, ExpressionEdit::Dropped);
                }
                *e = Edit::of(self.edit_text(v), v);
                true
            }
            Outcome::Formula(f, v) => {
                if let Some(setting) = &fx.setting {
                    typed::taken(setting, ExpressionEdit::To(f.clone()));
                }
                if let Some(v) = v {
                    (self.get_set)(Some(v));
                }
                *e = Edit::of(f, v.unwrap_or(value));
                v.is_some()
            }
            Outcome::Refused(why, unknown) => {
                e.refused = Some((e.text.clone(), why));
                e.unknown = unknown;
                false
            }
        }
    }

    /// Where `e` holds text refused, say in the job's log that it was not
    /// taken, why, and that the setting is still `kept`: its field is about
    /// to be taken away.
    fn say_left(&self, ctx: &egui::Context, e: &Edit, kept: f64) {
        if let Some((text, why)) = &e.refused {
            let label = typed::row_label().unwrap_or_else(|| "A field".into());
            pending::say(
                ctx,
                format!(
                    "{label}: '{text}' was not taken: {why}; it is still {}",
                    self.words(kept)
                ),
            );
        }
    }

    /// `from` moved by `steps` of the field's step, clear of what the
    /// arithmetic leaves past the ninth place, as a formula's number is, and
    /// stopped at the field's range: at its end where that is in it, or where
    /// it was; never further out of it than it was.
    fn stepped(&self, from: f64, steps: f64) -> f64 {
        if steps == 0.0 {
            return from;
        }
        let to = ((from + steps * self.step) * 1e9).round() / 1e9;
        if let Some(b) = self.most
            && to > b.at
            && to > from
        {
            return if !b.open && from < b.at { b.at } else { from };
        }
        if let Some(b) = self.least
            && to < b.at
            && to < from
        {
            return if !b.open && from > b.at { b.at } else { from };
        }
        to
    }

    /// The value `kept` as a new variable's, in a job in `unit`: a length
    /// with its unit (`38mm`, `1.5in`), a feed as the bare number of the
    /// job's unit a minute, anything else as the number it is.
    fn variable_value(&self, kept: f64, q: Quantity, unit: LengthUnit) -> String {
        let per = unit.millimetres();
        let inches = unit == LengthUnit::Inch;
        match q {
            Quantity::Length => {
                let suffix = if inches { "in" } else { "mm" };
                format!("{}{suffix}", show::to_edit(kept / per, inches))
            }
            q if q.measured() => show::to_edit(kept / per, inches),
            _ => show::to_edit(kept, self.noisy),
        }
    }
}

/// What a field holds while it is typed into, or after what was typed into
/// it was refused: kept by its name in egui's memory.
#[derive(Debug, Clone, Default)]
struct Edit {
    /// What is typed.
    text: String,
    /// What it was given to edit: what is typed is taken only where it
    /// differs.
    from: String,
    /// The value it was given for, by its bits: one changed by something
    /// else makes it stale.
    value: u64,
    /// What was typed and refused, and why.
    refused: Option<(String, String)>,
    /// Which showing of the panel it was refused in ([`pending::showing`]).
    showing: u64,
    /// The one name what was refused reads that is no variable.
    unknown: Option<String>,
    /// The name list of a formula typed.
    list: formula::List,
}

impl Edit {
    fn of(text: String, value: f64) -> Self {
        Self {
            from: text.clone(),
            text,
            value: value.to_bits(),
            ..Self::default()
        }
    }

    /// Whether what is typed has been refused already.
    fn tried(&self) -> bool {
        self.refused.as_ref().is_some_and(|(t, _)| *t == self.text)
    }
}

/// A drag going on: what it started from and where it has got.
#[derive(Debug, Clone, Copy, Default)]
struct Drag {
    from: f64,
    now: f64,
    cancelled: bool,
}

/// Where a value that may be left out is named while its fields are
/// drawn ([`may_leave_out`]).
fn leave_out_id() -> egui::Id {
    egui::Id::new("field: may be left out")
}

/// Draw `add`'s fields, of a value that may be left out: each one's menu
/// offers to leave it out. Whether one was asked to.
pub fn may_leave_out<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> (R, bool) {
    let key = ui.id().with("leave out asked");
    let was = ui.data(|d| d.get_temp::<Option<egui::Id>>(leave_out_id()).flatten());
    ui.data_mut(|d| d.insert_temp(leave_out_id(), Some(key)));
    let out = add(ui);
    ui.data_mut(|d| d.insert_temp(leave_out_id(), was));
    let asked = ui.data_mut(|d| d.remove_temp::<bool>(key)).unwrap_or(false);
    (out, asked)
}

/// Draw the fields `add` draws as narrow as their values let them be, for
/// fields side by side across a row (X, Y, Z).
pub fn narrow<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    scoped(ui, narrow_id(), true, add)
}

/// Draw the fields `add` draws marked wrong where `wrong`, for a value a
/// check of what it is part of refuses, as a tool's checks refuse a corner
/// larger than its radius: the row says why.
pub fn marked<R>(ui: &mut egui::Ui, wrong: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    scoped(ui, marked_id(), wrong, add)
}

/// `add` drawn with `on` kept under `id` while it is.
fn scoped<R>(ui: &mut egui::Ui, id: egui::Id, on: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let was = flag(ui, id);
    ui.data_mut(|d| d.insert_temp(id, on));
    let out = add(ui);
    ui.data_mut(|d| d.insert_temp(id, was));
    out
}

/// What is kept under `id` ([`scoped`]).
fn flag(ui: &egui::Ui, id: egui::Id) -> bool {
    ui.data(|d| d.get_temp::<bool>(id).unwrap_or(false))
}

fn narrow_id() -> egui::Id {
    egui::Id::new("field: narrow")
}

fn marked_id() -> egui::Id {
    egui::Id::new("field: marked")
}

/// Select all of `text` in the text edit named `id`.
fn select_all_of(ctx: &egui::Context, id: egui::Id, text: &str) {
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::default(),
            egui::text::CCursor::new(text.chars().count()),
        )));
    state.store(ctx, id);
}

/// How wide `text` is in `font`.
fn wide(ui: &egui::Ui, text: &str, font: &egui::FontId) -> f32 {
    if text.is_empty() {
        0.0
    } else {
        widgets::text_width(ui, text, font)
    }
}

/// Where a field's parts go in its rect.
struct Layout {
    /// From the left edge to where the value may start.
    left: f32,
    /// From where the value may end to the right edge.
    right: f32,
    /// From where its unit ends to the right edge: the field's padding, or
    /// its arrows where it has them.
    edge: f32,
}

/// How wide the pair of arrows at the right of a whole number's field is.
const ARROWS: f32 = 14.0;

impl egui::Widget for Number<'_> {
    #[allow(clippy::too_many_lines)]
    fn ui(mut self, ui: &mut egui::Ui) -> egui::Response {
        let input = show::input(ui.ctx());
        match self.input_places {
            Some(LengthUnit::Mm) => self.decimals = input.mm_decimals,
            Some(LengthUnit::Inch) => self.decimals = input.inch_decimals,
            None => {}
        }
        let place = typed::field_made();
        let fx = Fx::of(ui, self.setting.as_deref(), self.derived, &place);
        #[cfg(any(test, feature = "testing"))]
        typed::note_field(typed::Field {
            setting: fx.setting.clone(),
            prefix: fx
                .form
                .as_ref()
                .map(|f| f.prefix().to_string())
                .unwrap_or_default(),
            of: fx.form.as_ref().map_or("", |f| f.of()),
            why_not: fx.keeps.as_ref().err().cloned(),
            least: self.least.map(|b| (b.at, b.open)),
            most: self.most.map(|b| (b.at, b.open)),
            whole: self.integral,
            derived: self.derived,
            ..typed::Field::default()
        });
        // Named by its setting, so the keyboard stays in it as the rows
        // around it come and go; one that names none by its place in its row.
        // One worked out from a setting stands in a row of its own that
        // names the same setting, and is another field than the setting's.
        let id = match (self.id, self.id_salt, &self.setting, place.key) {
            (Some(id), _, _, _) => id,
            (None, Some(salt), _, _) => ui.id().with(salt),
            (None, None, Some(setting), _) => ui.id().with(("field", setting.as_str())),
            (None, None, None, Some(key)) if self.derived => {
                ui.id().with(("field worked out", key, place.k))
            }
            (None, None, None, Some(key)) => ui.id().with(("field", key, place.k)),
            (None, None, None, None) => {
                let id = ui.next_auto_id();
                ui.skip_ahead_auto_ids(1);
                id
            }
        };
        let ctx = ui.ctx().clone();
        let value = (self.get_set)(None);
        let enabled = ui.is_enabled();

        let mut edit: Option<Edit> = ui.data(|d| d.get_temp(id));
        if enabled {
            ui.memory_mut(|m| m.interested_in_focus(id, ui.layer_id()));
        }
        let focused = enabled && ui.memory(|m| m.has_focus(id));
        // Whether the keyboard has come in since the field was last drawn.
        let gained = ui.data_mut(|d| {
            let had = d.get_temp::<bool>(id.with("had keyboard")).unwrap_or(false);
            d.insert_temp(id.with("had keyboard"), focused);
            focused && !had
        });
        let mut changed = false;

        // Left: what was typed is taken, where it was changed.
        if !focused {
            let leaving = pending::leaving(&ctx, id);
            pending::done(&ctx, id);
            let showing = pending::showing(&ctx);
            edit = edit.filter(|e| {
                e.value == value.to_bits() && (e.refused.is_none() || e.showing == showing)
            });
            if let Some(mut e) = edit.take() {
                if e.tried() {
                    edit = Some(e);
                } else if e.text != e.from {
                    changed |= self.take(&mut e, &fx);
                    if e.refused.is_some() {
                        e.showing = showing;
                        edit = Some(e);
                    }
                }
            }
            // About to be taken away: what it refused is said in the log,
            // there being no field left to say it.
            if leaving && let Some(e) = edit.take() {
                self.say_left(&ctx, &e, value);
                ui.data_mut(|d| d.remove_temp::<Edit>(id));
            }
        }
        let value = (self.get_set)(None);

        // The size: as wide typed into as at rest.
        let value_font = egui::FontId::monospace(VALUE_TEXT);
        let unit_font = egui::FontId::monospace(UNIT_TEXT);
        let pad = theme::SPACE_3;
        let gap = ui.spacing().icon_spacing;
        let mark = if fx.formula.is_some() { "ƒ" } else { "" };
        let mark_wide = wide(ui, "ƒ", &unit_font) + gap;
        let before = [mark, self.prefix.as_str()]
            .into_iter()
            .filter(|t| !t.is_empty())
            .map(|t| wide(ui, t, &unit_font) + gap)
            .sum::<f32>();
        let unit_wide = wide(ui, &self.unit, &unit_font);
        let after = if self.unit.is_empty() {
            0.0
        } else {
            unit_wide + gap
        };
        // A whole number has a pair of arrows that step it by a click.
        let arrows = self.integral && !self.derived && !self.typed_only;
        let edge = if arrows { ARROWS + theme::SPACE_1 } else { pad };
        let layout = Layout {
            left: pad + before,
            right: edge + after,
            edge,
        };
        let rest = self.rest_text(value);
        let digit = wide(ui, "0", &value_font);
        // Room for its largest value where it is a whole number that has
        // one, and for so many digits otherwise.
        #[allow(clippy::cast_precision_loss)]
        let least_room = self
            .most
            .filter(|b| self.integral && b.at.is_finite())
            .map_or(DIGITS as f32 * digit, |b| {
                wide(ui, &self.rest_text(b.at), &value_font)
            });
        let room = wide(ui, &rest, &value_font).max(least_room);
        let narrow = flag(ui, narrow_id());
        let marked = flag(ui, marked_id());
        let mut width = layout.left + room + layout.right;
        if !narrow {
            width = width.max(WIDTH);
        }
        let size = egui::vec2(width.ceil(), ui.spacing().interact_size.y);
        let (_, space) = ui.allocate_space(size);
        let rect = egui::Align2::LEFT_CENTER.align_size_within_rect(size, space);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let frame_at = child.painter().add(egui::Shape::Noop);
        let names = fx.reads().map(|r| formula::names(r)).unwrap_or_default();
        let menu_rect = ctx.memory(|m| m.area_rect(id.with("menu")));
        let mut opening = None;
        // Whether a formula being typed lies open over the field.
        let mut covered = false;

        let shown_text;
        let mut response = if focused {
            // Everything selected as the keyboard comes in, by Tab or a click.
            let mut select_all = edit.is_none() || gained;
            let mut e = edit
                .take()
                .filter(|e| e.value == value.to_bits() || e.text != e.from)
                .unwrap_or_else(|| Edit::of(self.start_text(&fx, value), value));
            // Open wide while a formula is typed: one it had, or one begun.
            let opened = |e: &Edit| {
                fx.keeps.is_ok() && (fx.formula.is_some() || formula::reads_a_name(&e.text))
            };
            // The name list first: it takes the keys it moves by.
            if opened(&e) {
                formula::list_keys(&ctx, id, &mut e.text, &mut e.list, &names);
            }
            let mut leave = false;
            let (enter, escape, steps, menu_key) = ui.input_mut(|i| {
                let enter = i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
                let escape = i.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
                let menu_key = i.consume_key(egui::Modifiers::SHIFT, egui::Key::F10);
                let mut steps = 0.0_f64;
                i.events.retain(|ev| match ev {
                    egui::Event::Key {
                        key: key @ (egui::Key::ArrowUp | egui::Key::ArrowDown),
                        pressed,
                        modifiers,
                        ..
                    } => {
                        if *pressed {
                            let by = if modifiers.shift {
                                10.0
                            } else if modifiers.alt && !self.integral {
                                0.1
                            } else {
                                1.0
                            };
                            steps += if *key == egui::Key::ArrowUp { by } else { -by };
                        }
                        false
                    }
                    _ => true,
                });
                (enter, escape, steps, menu_key)
            });
            if menu_key {
                opening = Some(formula::Opening::Field);
            }
            if escape {
                if e.text != e.from || e.refused.is_some() {
                    e = Edit::of(self.start_text(&fx, value), value);
                    select_all = true;
                } else {
                    leave = true;
                }
            }
            // Up and Down step a plain number; on a formula they do nothing.
            if steps != 0.0
                && !self.typed_only
                && let Ok(base) = self.kept_of(&e.text)
            {
                let to = self.stepped(base, steps);
                e.text = self.edit_text(to);
                select_all = true;
            }
            // Asked to finish, as before the job is saved: taken as Enter
            // takes it, and, where the field is about to go, let go.
            let asked = pending::asked(&ctx);
            if enter || asked.is_some() {
                changed |= self.take(&mut e, &fx);
                select_all = true;
            }
            if asked == Some(true) {
                self.say_left(&ctx, &e, value);
                leave = true;
            }
            if select_all {
                select_all_of(&ctx, id, &e.text);
            }
            let wide_open = opened(&e) && !leave;
            covered = wide_open;
            let mut keep = Vec::new();
            let mut make = false;
            let mut r = if wide_open {
                let reads = fx.reads().map(|r| r.unit_line()).unwrap_or_default();
                let refused = e
                    .refused
                    .clone()
                    .filter(|_| e.tried())
                    .map(|(_, why)| (why, e.unknown.clone()));
                let mut text = std::mem::take(&mut e.text);
                let mut list = std::mem::take(&mut e.list);
                let first = formula::first_open(&ctx, id);
                let o = {
                    let live = |t: &str| self.live(t, &fx);
                    formula::open(
                        ui,
                        formula::Open {
                            id,
                            slot: rect,
                            text: &mut text,
                            list: &mut list,
                            names: &names,
                            unit_line: reads,
                            live: &live,
                            refused,
                            mark: "ƒ",
                            unit: &self.unit,
                            font: value_font.clone(),
                        },
                    )
                };
                e.text = text;
                e.list = list;
                // Tab puts a name in while the list is open, and goes on
                // once it is not.
                let listing = formula::list_open(&ctx, id, &e.text, &e.list, &names);
                ui.memory_mut(|m| {
                    m.set_focus_lock_filter(
                        id,
                        egui::EventFilter {
                            tab: listing,
                            ..KEYS
                        },
                    );
                });
                o.keep_keyboard(ui, id, first);
                keep.extend(o.rects);
                make = o.make;
                child.painter().set(frame_at, egui::Shape::Noop);
                o.response
            } else {
                #[allow(clippy::cast_possible_truncation)]
                let margin = egui::Margin {
                    left: layout.left.min(127.0) as i8,
                    right: layout.right.min(127.0) as i8,
                    top: 0,
                    bottom: 0,
                };
                // The one place a number is typed into a text edit.
                #[allow(clippy::disallowed_methods)]
                child.add(
                    egui::TextEdit::singleline(&mut e.text)
                        .id(id)
                        .font(value_font.clone())
                        .text_color(theme::egui_color(theme::text_1()))
                        .frame(egui::Frame::new().inner_margin(margin))
                        .desired_width(rect.width())
                        .min_size(rect.size())
                        .horizontal_align(egui::Align::Max)
                        .vertical_align(egui::Align::Center)
                        .clip_text(true)
                        .return_key(None)
                        .event_filter(KEYS),
                )
            };
            keep.extend(menu_rect);
            // A press on what the open field shows under it, or on its menu,
            // keeps the keyboard in it.
            let pressed_inside = ctx.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer
                        .press_origin()
                        .is_some_and(|p| keep.iter().any(|k| k.contains(p)))
            });
            if !leave && pressed_inside && !ui.memory(|m| m.has_focus(id)) {
                ui.memory_mut(|m| m.request_focus(id));
            }
            if make && let (Some(unknown), Some(_)) = (e.unknown.clone(), fx.reads()) {
                formula::start_making(
                    &ctx,
                    formula::Making {
                        field: id,
                        name: unknown,
                        value: String::new(),
                        ask_value: true,
                        formula: Some(e.text.clone()),
                    },
                );
            }
            // The keyboard taken away as the field was drawn, by a click
            // elsewhere: what is typed is taken now, before anything drawn
            // after it reads the job.
            let lost = !leave && !ui.memory(|m| m.has_focus(id));
            if lost {
                changed |= self.take(&mut e, &fx);
            }
            if leave {
                ui.memory_mut(|m| m.surrender_focus(id));
                ui.data_mut(|d| d.remove_temp::<Edit>(id));
                pending::done(&ctx, id);
            } else {
                e.showing = pending::showing(&ctx);
                ui.data_mut(|d| d.insert_temp(id, e.clone()));
                if lost {
                    pending::done(&ctx, id);
                } else {
                    pending::typing(&ctx, id, e.text != e.from);
                }
            }
            // Changed as its value is, and not as its text is typed, which egui
            // says of any text edit.
            r.flags.set(egui::response::Flags::CHANGED, changed);
            shown_text = e.text.clone();
            let refused = e.refused.clone();
            let value = (self.get_set)(None);
            let wrong_now = self.wrong(value);
            if !wide_open {
                self.paint_parts(&child, rect, &layout, mark, None);
                let wrong = marked || refused.is_some() || wrong_now.is_some();
                child.painter().set(
                    frame_at,
                    look::shape(
                        rect,
                        look::State {
                            hovered: false,
                            focused: true,
                            wrong,
                        },
                    ),
                );
                let line = self.why_line(refused.as_ref(), wrong_now.as_deref(), None, value);
                if let Some(line) = line {
                    say_line(ui, id, rect, place.lines, line);
                }
            }
            r
        } else {
            let draggable =
                enabled && input.drag && !self.typed_only && fx.formula.is_none() && edit.is_none();
            let sense = if draggable {
                egui::Sense::click_and_drag()
            } else {
                egui::Sense::click()
            };
            let mut r = child.interact(rect, id, sense);
            let mut drag: Option<Drag> = ui.data(|d| d.get_temp(id.with("drag")));
            // A drag only once the pointer has plainly moved, however long it
            // was held: a press let go short of that is a click.
            let far = ui.input(
                |i| match (i.pointer.press_origin(), i.pointer.interact_pos()) {
                    (Some(origin), Some(at)) => origin.distance(at) > CLICK_SLOP,
                    _ => false,
                },
            );
            // A click on its ƒ opens its menu.
            let on_mark = fx.formula.is_some()
                && ui
                    .input(|i| i.pointer.interact_pos())
                    .is_some_and(|p| p.x < rect.left() + pad + mark_wide);
            if r.clicked() && on_mark {
                opening = Some(formula::Opening::Field);
            } else if r.clicked() || (r.drag_stopped() && drag.is_none()) {
                ui.memory_mut(|m| {
                    m.request_focus(id);
                    m.set_focus_lock_filter(id, KEYS);
                });
                ui.data_mut(|d| d.remove_temp::<Drag>(id.with("drag")));
                // All of what it will be given to edit selected, by the first
                // click.
                let text = edit
                    .as_ref()
                    .map_or_else(|| self.start_text(&fx, value), |e| e.text.clone());
                select_all_of(&ctx, id, &text);
            } else if draggable && r.dragged() && (drag.is_some() || far) {
                let (origin, at, fine) = ui.input(|i| {
                    (
                        i.pointer.press_origin(),
                        i.pointer.interact_pos(),
                        i.modifiers.shift,
                    )
                });
                let d = drag.get_or_insert(Drag {
                    from: value,
                    now: value,
                    cancelled: false,
                });
                if let (Some(origin), Some(at)) = (origin, at) {
                    let moved = (at.x - origin.x) - (at.y - origin.y);
                    let by = if fine && !self.integral { 0.1 } else { 1.0 };
                    let steps = f64::from((moved / DRAG_STEP).trunc());
                    d.now = self.stepped(d.from, steps * by);
                    // Written as it goes, so that whatever shows the job
                    // follows the drag; the whole drag is one step to undo.
                    if d.now.to_bits() != value.to_bits() {
                        (self.get_set)(Some(d.now));
                        changed = true;
                    }
                }
                ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            // egui ends a drag itself when Escape is pressed: that is the
            // drag cancelled, not let go.
            if r.drag_stopped()
                && let Some(d) = drag.as_mut()
            {
                d.cancelled |=
                    ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            }
            // Cancelled, what it started from is put back.
            if r.drag_stopped()
                && let Some(d) = drag.take()
                && d.cancelled
                && d.from.to_bits() != (self.get_set)(None).to_bits()
            {
                (self.get_set)(Some(d.from));
                changed = true;
            }
            ui.data_mut(|data| match drag {
                Some(d) if r.dragged() => {
                    data.insert_temp(id.with("drag"), d);
                }
                _ => {
                    data.remove_temp::<Drag>(id.with("drag"));
                }
            });
            if r.hovered() && drag.is_none() {
                let icon = if on_mark {
                    egui::CursorIcon::PointingHand
                } else {
                    egui::CursorIcon::Text
                };
                ctx.set_cursor_icon(icon);
            }
            if changed {
                r.mark_changed();
            }
            let value = (self.get_set)(None);
            let refused = edit.as_ref().and_then(|e| e.refused.clone());
            shown_text = match (&refused, drag) {
                (Some((text, _)), _) => text.clone(),
                (None, Some(d)) if !d.cancelled => self.rest_text(d.now),
                _ => self.rest_text(value),
            };
            self.paint_parts(&child, rect, &layout, mark, Some(&shown_text));
            let wrong_now = self.wrong(value);
            let wrong = marked || refused.is_some() || wrong_now.is_some() || fx.fault.is_some();
            child.painter().set(
                frame_at,
                look::shape(
                    rect,
                    look::State {
                        hovered: r.hovered(),
                        focused: false,
                        wrong,
                    },
                ),
            );
            let line = self.why_line(
                refused.as_ref(),
                wrong_now.as_deref(),
                fx.fault.as_deref(),
                value,
            );
            if let Some(line) = line {
                say_line(ui, id, rect, place.lines, line);
            }
            if let Some(f) = &fx.formula {
                typed::own_hover(rect);
                r = r.on_hover_ui(|ui| self.hover(ui, f, &fx));
            }
            r
        };
        if arrows && !covered {
            let by = self.arrows(ui, id, rect, enabled && fx.formula.is_none());
            if by != 0.0 {
                // From what is typed, where the field is typed into.
                let typing = ui.memory(|m| m.has_focus(id));
                let typed: Option<Edit> = ui.data(|d| d.get_temp(id));
                let from = (self.get_set)(None);
                let base = typed
                    .filter(|_| typing)
                    .and_then(|e| self.kept_of(&e.text).ok())
                    .unwrap_or(from);
                let to = self.stepped(base, by);
                if to.to_bits() != from.to_bits() {
                    (self.get_set)(Some(to));
                    response.mark_changed();
                }
                if typing {
                    let text = self.edit_text(to);
                    select_all_of(&ctx, id, &text);
                    ui.data_mut(|d| d.insert_temp(id, Edit::of(text, to)));
                }
            }
        }
        if response.secondary_clicked() {
            opening = Some(formula::Opening::Pointer);
        }
        self.menu(ui, &response, opening, &fx, id);
        self.making(ui, id, &fx);
        let value = (self.get_set)(None);
        response.widget_info(|| egui::WidgetInfo::drag_value(enabled, value));
        typed::note_input(typed::Input::Number, response.id);
        // Its value as text, at rest and typed into alike, so a reader of
        // the screen hears the same field as it goes from one to the other.
        let spoken = if focused {
            shown_text
        } else if self.prefix.is_empty() {
            self.with_unit(&shown_text)
        } else {
            format!("{} {}", self.prefix, self.with_unit(&shown_text))
        };
        let (least, most, step) = (
            self.least.map(|b| b.at / self.scale),
            self.most.map(|b| b.at / self.scale),
            self.step / self.scale,
        );
        ctx.accesskit_node_builder(response.id, |b| {
            if let Some(v) = least.filter(|v| v.is_finite()) {
                b.set_min_numeric_value(v);
            }
            if let Some(v) = most.filter(|v| v.is_finite()) {
                b.set_max_numeric_value(v);
            }
            if !self.typed_only {
                b.set_numeric_value_step(step);
            }
            b.clear_label();
            b.set_value(spoken);
        });
        response
    }
}

impl Number<'_> {
    /// The pair of small arrows at the right of a whole number's field, in
    /// `rect`: how many steps a click on one asks for, ten with Shift. Dim
    /// and not to be pressed unless `live`. Up and Down do the same from the
    /// keyboard, so the arrows take no place in the Tab order.
    fn arrows(&self, ui: &egui::Ui, id: egui::Id, rect: egui::Rect, live: bool) -> f64 {
        let column = egui::Rect::from_min_max(
            egui::pos2(rect.right() - ARROWS, rect.top() + 1.0),
            egui::pos2(rect.right() - 1.0, rect.bottom() - 1.0),
        );
        let (upper, lower) = column.split_top_bottom_at_fraction(0.5);
        let sense = if live {
            egui::Sense::CLICK
        } else {
            egui::Sense::hover()
        };
        let mut by = 0.0;
        for (half, name, up) in [(upper, "one more", true), (lower, "one fewer", false)] {
            let r = ui.interact(half, id.with(name), sense);
            let color = if !live {
                theme::egui_color(theme::text_3()).gamma_multiply(0.5)
            } else if r.hovered() {
                theme::egui_color(theme::text_1())
            } else {
                theme::egui_color(theme::text_3())
            };
            // A small triangle pointing the way it steps.
            let (c, tip) = (half.center(), if up { -2.0 } else { 2.0 });
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(c.x - 3.5, c.y - tip),
                    egui::pos2(c.x + 3.5, c.y - tip),
                    egui::pos2(c.x, c.y + tip),
                ],
                color,
                egui::Stroke::NONE,
            ));
            if live && r.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if r.clicked() {
                let many = if ui.input(|i| i.modifiers.shift) {
                    10.0
                } else {
                    1.0
                };
                by += if up { many } else { -many };
            }
        }
        by
    }

    /// Paint the field's ƒ, prefix and unit, quiet, and its value at rest,
    /// `text`, right-aligned in the room between them.
    fn paint_parts(
        &self,
        ui: &egui::Ui,
        rect: egui::Rect,
        layout: &Layout,
        mark: &str,
        text: Option<&str>,
    ) {
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        let unit_font = egui::FontId::monospace(UNIT_TEXT);
        let quiet = theme::egui_color(theme::text_3());
        let gap = ui.spacing().icon_spacing;
        let mut x = rect.left() + theme::SPACE_3;
        let mid = rect.center().y;
        if !mark.is_empty() {
            let r = painter.text(
                egui::pos2(x, mid),
                egui::Align2::LEFT_CENTER,
                mark,
                unit_font.clone(),
                theme::egui_color(theme::accent()),
            );
            x = r.right() + gap;
        }
        if !self.prefix.is_empty() {
            painter.text(
                egui::pos2(x, mid),
                egui::Align2::LEFT_CENTER,
                &self.prefix,
                unit_font.clone(),
                quiet,
            );
        }
        if !self.unit.is_empty() {
            painter.text(
                egui::pos2(rect.right() - layout.edge, mid),
                egui::Align2::RIGHT_CENTER,
                &self.unit,
                unit_font,
                quiet,
            );
        }
        if let Some(text) = text {
            let room = egui::Rect::from_x_y_ranges(
                (rect.left() + layout.left)..=(rect.right() - layout.right),
                rect.y_range(),
            );
            painter
                .with_clip_rect(room.intersect(painter.clip_rect()))
                .text(
                    egui::pos2(room.right(), mid),
                    egui::Align2::RIGHT_CENTER,
                    text,
                    egui::FontId::monospace(VALUE_TEXT),
                    theme::egui_color(theme::text_1()),
                );
        }
    }

    /// Why what was typed, `refused`, the value as it is, `wrong`, or the
    /// formula it keeps, `fault`, is wrong, with what still holds.
    fn why_line(
        &self,
        refused: Option<&(String, String)>,
        wrong: Option<&str>,
        fault: Option<&str>,
        value: f64,
    ) -> Option<String> {
        Some(match (refused, fault, wrong) {
            (Some((_, why)), _, _) => format!("{why}; still {}", self.words(value)),
            (None, Some(why), _) => format!(
                "its formula cannot be worked out: {why}; still {}",
                self.words(value)
            ),
            (None, None, Some(why)) => why.to_string(),
            (None, None, None) => return None,
        })
    }

    /// The hover of a field keeping formula `f`: the formula, why it cannot
    /// be worked out where it cannot, and what each name it reads comes to.
    fn hover(&self, ui: &mut egui::Ui, f: &str, fx: &Fx) {
        ui.label(widgets::mono(f, theme::TEXT_SM));
        if let Some(why) = &fx.fault {
            ui.add(egui::Label::new(widgets::error_text(why)).wrap());
        }
        let (Some(form), Some(reads)) = (&fx.form, fx.reads()) else {
            return;
        };
        let m = crate::measure::Measure::of(reads.unit);
        let mut seen: Vec<&str> = Vec::new();
        if let Ok(expr) = Expr::parse(f) {
            for (name, _) in expr.names() {
                if seen.contains(&name) {
                    continue;
                }
                seen.push(name);
                let is = reads.variable(name).map(str::to_string).or_else(|| {
                    form.reads_now(name)
                        .map(|a| crate::formulas::amount_text(a, m))
                });
                let is = is.unwrap_or_else(|| "no value".into());
                ui.label(
                    egui::RichText::new(format!("{name} = {is}"))
                        .size(theme::TEXT_SM)
                        .color(theme::egui_color(theme::text_2())),
                );
            }
        }
        ui.label(widgets::hint_text("right-click, or click the ƒ, for more").size(theme::TEXT_SM));
    }

    /// The field's menu, opened as `opening` says this frame or still open,
    /// and what was chosen from it done.
    fn menu(
        &mut self,
        ui: &egui::Ui,
        r: &egui::Response,
        opening: Option<formula::Opening>,
        fx: &Fx,
        id: egui::Id,
    ) {
        let value = (self.get_set)(None);
        let none: Vec<(String, String)> = Vec::new();
        let variables = fx.reads().map_or(&none, |r| &r.variables);
        let differs = match (&fx.form, &fx.setting) {
            (Some(f), Some(s)) => f.differs(s),
            _ => false,
        };
        let m = formula::Menu {
            formulas: fx.keeps.is_ok(),
            variables,
            remove: fx.formula.as_ref().map(|_| self.words(value)),
            default: differs,
            leave_out: fx.leave_out.is_some(),
        };
        let Some(choice) = formula::menu(ui, r, opening, &m) else {
            return;
        };
        let ctx = ui.ctx();
        match choice {
            formula::Choice::MakeVariable => {
                if let (Some(reads), Some(setting), Ok(q)) = (fx.reads(), &fx.setting, &fx.keeps) {
                    formula::start_making(
                        ctx,
                        formula::Making {
                            field: id,
                            name: formula::name_for(setting, reads),
                            value: self.variable_value(value, *q, reads.unit),
                            ask_value: false,
                            formula: None,
                        },
                    );
                }
            }
            formula::Choice::Insert(name) => {
                let mut e: Edit = ui
                    .data(|d| d.get_temp(id))
                    .unwrap_or_else(|| Edit::of(self.start_text(fx, value), value));
                if fx.formula.is_some() || formula::reads_a_name(&e.text) {
                    formula::insert_at_cursor(ctx, id, &mut e.text, &name);
                } else {
                    e.text.clone_from(&name);
                    formula::put_cursor(ctx, id, name.chars().count());
                }
                e.list.closed_for = Some(name);
                ui.data_mut(|d| {
                    d.insert_temp(id, e);
                    // Not as the keyboard comes in afresh, all selected.
                    d.insert_temp(id.with("had keyboard"), true);
                });
                ui.memory_mut(|m| m.request_focus(id));
            }
            formula::Choice::Remove => {
                if let Some(setting) = &fx.setting {
                    typed::taken(setting, ExpressionEdit::Dropped);
                }
            }
            formula::Choice::Default => {
                if let Some(setting) = &fx.setting {
                    typed::reset(setting);
                }
            }
            formula::Choice::LeaveOut => {
                if let Some(key) = fx.leave_out {
                    ui.data_mut(|d| d.insert_temp(key, true));
                }
            }
        }
    }

    /// The popup making a variable, where this field opened one: once it is
    /// made, the field keeps the formula reading it, and the keyboard is
    /// back in the field.
    fn making(&mut self, ui: &egui::Ui, id: egui::Id, fx: &Fx) {
        let (Some(reads), Some(setting)) = (fx.reads(), &fx.setting) else {
            return;
        };
        let Some(made) = formula::making(ui, id, reads) else {
            return;
        };
        let ctx = ui.ctx();
        typed::taken(setting, ExpressionEdit::To(made.formula.clone()));
        let value = (self.get_set)(None);
        // The keyboard back in the field, after the formula, the list
        // closed for the name just made.
        let mut e = Edit::of(made.formula, value);
        e.list.closed_for = Some(made.name.clone());
        formula::put_cursor(ctx, id, e.text.chars().count());
        formula::hand_made(ctx, made.name, made.variable);
        ui.data_mut(|d| {
            d.insert_temp(id, e);
            d.insert_temp(id.with("had keyboard"), true);
        });
        ui.memory_mut(|m| m.request_focus(id));
    }
}

/// Say `line`, why a field's text or value is wrong: on a line under its
/// row, where it is in a row that draws one (`in_row`), or else just under
/// the field, over what is below it, for as long as it is wrong. A frame
/// marked wrong is never without its reason in sight.
fn say_line(ui: &egui::Ui, id: egui::Id, rect: egui::Rect, in_row: bool, line: String) {
    if in_row {
        typed::refused(line);
        return;
    }
    egui::Area::new(id.with("why"))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.left_bottom() + egui::vec2(0.0, 2.0))
        .interactable(false)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(widgets::error_text(line));
            });
        });
}
