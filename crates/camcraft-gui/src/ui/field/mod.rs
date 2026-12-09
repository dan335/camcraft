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
//! - A field is named by the row it is in and its place there
//!   ([`crate::ui::typed`]), so the keyboard stays in it as rows and
//!   buttons come and go around it.
//!
//! [`look`] draws each state from the palette alone.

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

use eframe::egui;

use camcraft_core::job::LengthUnit;
use camcraft_core::job::quantity::Quantity;

use crate::ui::{theme, typed, widgets};
use read::{Kind, Read};

pub use look::paint_focus_ring;

/// How wide a field is at the least: so fields down a form's column are one
/// width, a value with its unit in each.
pub const WIDTH: f32 = 128.0;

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

    /// No less than `least`.
    pub fn at_least(mut self, least: f64) -> Self {
        self.least = Some(Bound {
            at: least,
            open: false,
        });
        self
    }

    /// More than `least`, which is itself out.
    pub fn more_than(mut self, least: f64) -> Self {
        self.least = Some(Bound {
            at: least,
            open: true,
        });
        self
    }

    /// Less than `most`, which is itself out.
    pub fn less_than(mut self, most: f64) -> Self {
        self.most = Some(Bound {
            at: most,
            open: true,
        });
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

    /// The most places shown at rest.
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
    pub fn worked_out(mut self) -> Self {
        self.noisy = true;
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
    /// A formula, handed to the row.
    Handed,
    /// Nothing, and why.
    Refused(String),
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
        match read::read(text) {
            Read::Shown(v) => Ok(v * self.scale),
            Read::Millimetres(mm) if self.takes == Some(Kind::Length) => Ok(mm),
            Read::Millimetres(_) => Err(Read::Refused(Kind::Length.not_here())),
            Read::Unit(kind, v) if self.takes == Some(kind) => Ok(v),
            Read::Unit(kind, _) => Err(Read::Refused(kind.not_here())),
            other => Err(other),
        }
    }

    /// What typing `text` into the field at `place` comes to.
    fn attempt(&self, text: &str, place: &typed::Place) -> Outcome {
        match self.kept_of(text) {
            Ok(v) => match self.wrong(v) {
                Some(why) => Outcome::Refused(why),
                None => Outcome::Took(v),
            },
            Err(Read::Formula(f)) if place.formulas => {
                typed::hand_formula(place.k, f);
                Outcome::Handed
            }
            Err(Read::Formula(_)) => Outcome::Refused("a formula cannot be kept here".into()),
            Err(Read::Refused(why)) => Outcome::Refused(why.into()),
            Err(Read::Shown(_) | Read::Millimetres(_) | Read::Unit(..)) => {
                Outcome::Refused("not a number".into())
            }
        }
    }

    /// Take what is typed into `e` at `place`, where it was changed: the
    /// value set, a formula handed to the row, or the text refused. Whether
    /// the value was set.
    fn take(&mut self, e: &mut Edit, place: &typed::Place) -> bool {
        if e.text == e.from {
            return false;
        }
        match self.attempt(&e.text, place) {
            Outcome::Took(v) => {
                (self.get_set)(Some(v));
                *e = Edit::of(self.edit_text(v), v);
                true
            }
            Outcome::Handed => {
                e.from = e.text.clone();
                e.refused = None;
                false
            }
            Outcome::Refused(why) => {
                e.refused = Some((e.text.clone(), why));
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

    /// `from` moved to `to`, stopped at the field's range: at its end where
    /// that is in it, or where it was; never further out of it than it was.
    fn stopped(&self, from: f64, to: f64) -> f64 {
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
}

impl Edit {
    fn of(text: String, value: f64) -> Self {
        Self {
            from: text.clone(),
            text,
            value: value.to_bits(),
            refused: None,
        }
    }
}

/// A drag going on: what it started from and where it has got.
#[derive(Debug, Clone, Copy, Default)]
struct Drag {
    from: f64,
    now: f64,
    cancelled: bool,
}

/// Refuse `text`, a formula typed into the field named `id`, for `why`: as
/// a row says, once it is drawn, that a field of it cannot keep one. The
/// field shows it refused from the next frame.
pub fn refuse(ctx: &egui::Context, id: egui::Id, text: String, why: String) {
    ctx.data_mut(|d| d.insert_temp(id.with(REFUSE), (text, why)));
    ctx.request_repaint();
}

/// What a refusal handed to a field later is kept under ([`refuse`]).
const REFUSE: &str = "refused later";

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
}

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
        let id = match (self.id_salt, place.key) {
            (Some(salt), _) => ui.id().with(salt),
            (None, Some(key)) => ui.id().with(("field", key, place.k)),
            (None, None) => {
                let id = ui.next_auto_id();
                ui.skip_ahead_auto_ids(1);
                id
            }
        };
        typed::field_named(id);
        let value = (self.get_set)(None);
        let enabled = ui.is_enabled();

        let mut edit: Option<Edit> = ui.data(|d| d.get_temp(id));
        if let Some((text, why)) =
            ui.data_mut(|d| d.remove_temp::<(String, String)>(id.with(REFUSE)))
        {
            edit = Some(Edit {
                refused: Some((text.clone(), why)),
                text,
                ..Edit::of(self.edit_text(value), value)
            });
        }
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
            let leaving = pending::leaving(ui.ctx(), id);
            pending::done(ui.ctx(), id);
            edit = edit.filter(|e| e.value == value.to_bits());
            if let Some(mut e) = edit.take() {
                let tried = e.refused.as_ref().is_some_and(|(t, _)| *t == e.text);
                if tried {
                    edit = Some(e);
                } else if e.text != e.from {
                    match self.attempt(&e.text, &place) {
                        Outcome::Took(v) => {
                            (self.get_set)(Some(v));
                            changed = true;
                        }
                        Outcome::Handed => {}
                        Outcome::Refused(why) => {
                            e.refused = Some((e.text.clone(), why));
                            edit = Some(e);
                        }
                    }
                }
            }
            // About to be taken away: what it refused is said in the log,
            // there being no field left to say it.
            if leaving && let Some(e) = edit.take() {
                self.say_left(ui.ctx(), &e, value);
                ui.data_mut(|d| d.remove_temp::<Edit>(id));
            }
        }
        let value = (self.get_set)(None);

        // The size: as wide typed into as at rest.
        let value_font = egui::FontId::monospace(VALUE_TEXT);
        let unit_font = egui::FontId::monospace(UNIT_TEXT);
        let pad = theme::SPACE_3;
        let gap = ui.spacing().icon_spacing;
        let mark = if place.with_formula { "ƒ" } else { "" };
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
        let layout = Layout {
            left: pad + before,
            right: pad + after,
        };
        let rest = self.rest_text(value);
        let digit = wide(ui, "0", &value_font);
        #[allow(clippy::cast_precision_loss)]
        let room = wide(ui, &rest, &value_font).max(DIGITS as f32 * digit);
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

        let shown_text;
        let response = if focused {
            // Everything selected as the keyboard comes in, by Tab or a click.
            let mut select_all = edit.is_none() || gained;
            let mut e = edit
                .take()
                .filter(|e| e.value == value.to_bits() || e.text != e.from)
                .unwrap_or_else(|| Edit::of(self.edit_text(value), value));
            let mut leave = false;
            let (enter, escape, steps) = ui.input_mut(|i| {
                let enter = i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
                let escape = i.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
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
                (enter, escape, steps)
            });
            if escape {
                if e.text != e.from || e.refused.is_some() {
                    e = Edit::of(self.edit_text(value), value);
                    select_all = true;
                } else {
                    leave = true;
                }
            }
            if steps != 0.0
                && let Ok(base) = self.kept_of(&e.text)
            {
                let to = self.stopped(base, base + steps * self.step);
                e.text = self.edit_text(to);
                select_all = true;
            }
            // Asked to finish, as before the job is saved: taken as Enter
            // takes it, and, where the field is about to go, let go.
            let asked = pending::asked(ui.ctx());
            if enter || asked.is_some() {
                changed |= self.take(&mut e, &place);
                select_all = true;
            }
            if asked == Some(true) {
                self.say_left(ui.ctx(), &e, value);
                leave = true;
            }
            if select_all {
                select_all_of(ui.ctx(), id, &e.text);
            }
            #[allow(clippy::cast_possible_truncation)]
            let margin = egui::Margin {
                left: layout.left.min(127.0) as i8,
                right: layout.right.min(127.0) as i8,
                top: 0,
                bottom: 0,
            };
            // The one place a number is typed into a text edit.
            #[allow(clippy::disallowed_methods)]
            let mut r = child.add(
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
            );
            // The keyboard taken away as the field was drawn, by a click
            // elsewhere: what is typed is taken now, before anything drawn
            // after it reads the job.
            let lost = !leave && !ui.memory(|m| m.has_focus(id));
            if lost {
                changed |= self.take(&mut e, &place);
            }
            if leave {
                ui.memory_mut(|m| m.surrender_focus(id));
                ui.data_mut(|d| d.remove_temp::<Edit>(id));
                pending::done(ui.ctx(), id);
            } else {
                ui.data_mut(|d| d.insert_temp(id, e.clone()));
                if lost {
                    pending::done(ui.ctx(), id);
                } else {
                    pending::typing(ui.ctx(), id, e.text != e.from);
                }
            }
            if changed {
                r.mark_changed();
            }
            shown_text = e.text.clone();
            let refused = e.refused.clone();
            self.paint_parts(&child, rect, &layout, mark, None);
            let value = (self.get_set)(None);
            let wrong_now = self.wrong(value);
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
            self.say_why(ui, id, rect, &place, refused, wrong_now.as_deref(), value);
            r
        } else {
            let draggable = enabled && input.drag && !place.with_formula && edit.is_none();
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
            if r.clicked() || (r.drag_stopped() && drag.is_none()) {
                ui.memory_mut(|m| {
                    m.request_focus(id);
                    m.set_focus_lock_filter(id, KEYS);
                });
                ui.data_mut(|d| d.remove_temp::<Drag>(id.with("drag")));
                // All of what it will be given to edit selected, by the first
                // click.
                let text = edit
                    .as_ref()
                    .map_or_else(|| self.edit_text(value), |e| e.text.clone());
                select_all_of(ui.ctx(), id, &text);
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
                    let step = if fine && !self.integral {
                        self.step / 10.0
                    } else {
                        self.step
                    };
                    let steps = f64::from((moved / DRAG_STEP).trunc());
                    d.now = self.stopped(d.from, d.from + steps * step);
                }
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            // egui ends a drag itself when Escape is pressed: that is the
            // drag cancelled, not let go.
            if r.drag_stopped()
                && let Some(d) = drag.as_mut()
            {
                d.cancelled |=
                    ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            }
            if r.drag_stopped()
                && let Some(d) = drag.take()
                && !d.cancelled
                && d.now.to_bits() != d.from.to_bits()
            {
                (self.get_set)(Some(d.now));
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
                ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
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
            let wrong = marked || refused.is_some() || wrong_now.is_some();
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
            self.say_why(ui, id, rect, &place, refused, wrong_now.as_deref(), value);
            r
        };
        let value = (self.get_set)(None);
        response.widget_info(|| egui::WidgetInfo::drag_value(enabled, value));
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
        ui.ctx().accesskit_node_builder(response.id, |b| {
            if let Some(v) = least.filter(|v| v.is_finite()) {
                b.set_min_numeric_value(v);
            }
            if let Some(v) = most.filter(|v| v.is_finite()) {
                b.set_max_numeric_value(v);
            }
            b.set_numeric_value_step(step);
            b.clear_label();
            b.set_value(spoken);
        });
        response
    }
}

impl Number<'_> {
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
                egui::pos2(rect.right() - theme::SPACE_3, mid),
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

    /// Say why what was typed, `refused`, or the value as it is, `wrong`,
    /// is wrong ([`say_line`]).
    #[allow(clippy::too_many_arguments)]
    fn say_why(
        &self,
        ui: &egui::Ui,
        id: egui::Id,
        rect: egui::Rect,
        place: &typed::Place,
        refused: Option<(String, String)>,
        wrong: Option<&str>,
        value: f64,
    ) {
        let line = match (refused, wrong) {
            (Some((_, why)), _) => format!("{why}; still {}", self.words(value)),
            (None, Some(why)) => why.to_string(),
            (None, None) => return,
        };
        say_line(ui, id, rect, place.lines, line);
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
