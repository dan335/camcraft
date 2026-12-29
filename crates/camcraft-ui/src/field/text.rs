//! The one text field every line of text in the app is typed into: a name,
//! a comment, a file name, a filter. It goes as a number field goes ([`super`]):
//!
//! - What is typed is **taken** on Enter, which keeps the keyboard in the
//!   field with all of it selected, or on leaving it: Tab, Shift+Tab, a click
//!   elsewhere, or anything that takes the field away ([`super::pending`]).
//!   Nothing is taken at a key, and text not changed takes nothing. What is
//!   taken has its ends trimmed.
//! - **Escape** puts back what the field held; pressed again, or with nothing
//!   typed, it leaves the field.
//! - What the field's owner refuses (a name another thing has, an empty
//!   name, a file name no system can keep) is **refused**: the text stays,
//!   the frame turns to the error colour, and a line says why and what still
//!   holds.
//! - It is as wide typed into as at rest, framed and ringed as a number
//!   field is.
//!
//! A **filter** ([`filter`]) is the one kind that acts as it is typed, since
//! all it does is show less; Escape clears it.
//!
//! One that holds a formula, as a variable's value does ([`Text::formula`]),
//! opens wide as a number field does while a formula is typed into it, the
//! names it may read listed under it and what it comes to now
//! ([`super::formula::open`]).

use std::rc::Rc;

use eframe::egui;

use super::formula::{self, Live, Reads};
use super::{KEYS, look, pending, say_line, select_all_of};
use crate::{theme, typed};

/// Takes what is typed, or refuses it and says why.
type Check<'a> = Box<dyn 'a + FnMut(&str) -> Result<(), String>>;

/// What a formula typed comes to now.
type LiveOf<'a> = Box<dyn 'a + Fn(&str) -> Live>;

/// What a text field does with what is typed.
enum Take<'a> {
    /// Takes it, or refuses it and says why.
    Checked(Check<'a>),
    /// Keeps it as it is typed: a filter.
    AsTyped(&'a mut String),
}

/// A text field ([`text`], [`checked`], [`filter`]).
#[must_use = "add it to a Ui: `ui.add(field::text(&mut s))`"]
pub struct Text<'a> {
    /// What it holds.
    value: String,
    take: Take<'a>,
    hint: String,
    width: Option<f32>,
    font: Option<egui::FontId>,
    id: Option<egui::Id>,
    /// What a formula typed into it may read, and what one comes to.
    formula: Option<(Rc<Reads>, LiveOf<'a>)>,
}

/// A field for `value`: what is typed is kept there once taken.
pub fn text(value: &mut String) -> Text<'_> {
    let now = value.clone();
    checked(now, move |to| {
        to.clone_into(value);
        Ok(())
    })
}

/// A field showing `value`, what is typed handed to `take` once taken: kept
/// where `take` keeps it, refused with `take`'s reason where it does not, as
/// a rename onto a name already used is.
pub fn checked<'a>(
    value: impl Into<String>,
    take: impl 'a + FnMut(&str) -> Result<(), String>,
) -> Text<'a> {
    Text {
        value: value.into(),
        take: Take::Checked(Box::new(take)),
        hint: String::new(),
        width: None,
        font: None,
        id: None,
        formula: None,
    }
}

/// A filter: what is typed is kept in `value` as it is typed, and Escape
/// clears it.
pub fn filter(value: &mut String) -> Text<'_> {
    Text {
        value: value.clone(),
        take: Take::AsTyped(value),
        hint: String::new(),
        width: None,
        font: None,
        id: None,
        formula: None,
    }
}

impl<'a> Text<'a> {
    /// Words shown quiet in the field while it is empty.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// As wide as `width`, typed into or not.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Its text in `font`, as a tool's name in the library is set larger.
    pub fn font(mut self, font: egui::FontId) -> Self {
        self.font = Some(font);
        self
    }

    /// Named `id`, where its place in a row does not name it: so what is
    /// typed into it stays with it as the panel around it changes.
    pub fn id(mut self, id: egui::Id) -> Self {
        self.id = Some(id);
        self
    }

    /// It holds a formula, as a variable's value does, reading what `reads`
    /// says, and coming to what `live` says as it is typed: it opens wide
    /// while one is typed into it.
    pub fn formula(mut self, reads: Rc<Reads>, live: impl 'a + Fn(&str) -> Live) -> Self {
        self.formula = Some((reads, Box::new(live)));
        self
    }

    fn is_filter(&self) -> bool {
        matches!(self.take, Take::AsTyped(_))
    }

    /// Take `text`, its ends trimmed, where it differs from what the field
    /// holds: whether it was kept, or why it was refused.
    fn take(&mut self, text: &str) -> Result<bool, String> {
        let text = if self.is_filter() { text } else { text.trim() };
        if text == self.value {
            return Ok(false);
        }
        match &mut self.take {
            Take::Checked(take) => take(text)?,
            Take::AsTyped(value) => text.clone_into(value),
        }
        text.clone_into(&mut self.value);
        Ok(true)
    }

    /// Take what is typed into `e`, where it was changed, as Enter does:
    /// kept, and given again to edit, or refused with its reason. Whether
    /// it was kept.
    fn take_typed(&mut self, e: &mut Edit) -> bool {
        if !e.typed() || e.tried() {
            return false;
        }
        match self.take(&e.text) {
            Ok(took) => {
                *e = Edit::of(&self.value);
                took
            }
            Err(why) => {
                e.refused = Some((e.text.clone(), why));
                false
            }
        }
    }

    /// Where `e` holds text refused, say in the job's log that it was not
    /// taken, why, and what still holds: its field is about to be taken
    /// away.
    fn say_left(&self, ctx: &egui::Context, e: &Edit) {
        if let Some((text, why)) = e.refused.as_ref().filter(|_| e.tried()) {
            let label = typed::row_label().unwrap_or_else(|| "A field".into());
            pending::say(
                ctx,
                format!(
                    "{label}: '{}' was not taken: {why}; it is still '{}'",
                    text.trim(),
                    self.value
                ),
            );
        }
    }
}

/// What a text field holds while it is typed into, or after what was typed
/// was refused: kept by its name in egui's memory.
#[derive(Debug, Clone, Default)]
struct Edit {
    /// What is typed.
    text: String,
    /// What it was given to edit: what is typed is taken only where it
    /// differs, and it goes stale where the field holds something else now.
    from: String,
    /// What was typed and refused, and why.
    refused: Option<(String, String)>,
    /// The name list of a formula typed.
    list: formula::List,
}

impl Edit {
    fn of(value: &str) -> Self {
        Self {
            text: value.to_string(),
            from: value.to_string(),
            refused: None,
            list: formula::List::default(),
        }
    }

    fn typed(&self) -> bool {
        self.text != self.from
    }

    /// Whether what is typed has been refused already.
    fn tried(&self) -> bool {
        self.refused.as_ref().is_some_and(|(t, _)| *t == self.text)
    }
}

impl egui::Widget for Text<'_> {
    #[allow(clippy::too_many_lines)]
    fn ui(mut self, ui: &mut egui::Ui) -> egui::Response {
        let (key, k, lines) = typed::text_made();
        let id = match (self.id, key) {
            (Some(id), _) => id,
            (None, Some(key)) => ui.id().with(("text", key, k)),
            (None, None) => {
                let id = ui.next_auto_id();
                ui.skip_ahead_auto_ids(1);
                id
            }
        };
        let ctx = ui.ctx().clone();
        let enabled = ui.is_enabled();
        let filter = self.is_filter();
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
        // What it holds, typed into or refused; stale once what the field
        // holds is changed by something else, unless typed into still.
        let mut e = ui
            .data(|d| d.get_temp::<Edit>(id))
            .filter(|e| e.from == self.value || (focused && e.typed()))
            .unwrap_or_else(|| Edit::of(&self.value));

        // All of it selected as the keyboard comes in by Tab. Brought by a
        // press, the text edit has put the cursor where the press was, and
        // what the press is then drawn across is selected from there: all
        // of it is selected only once the press is let go as a click.
        let by_press_id = id.with("keyboard by a press");
        let mut by_press = ui.data(|d| d.get_temp::<bool>(by_press_id).unwrap_or(false));
        let mut select_all = gained && !by_press;
        let mut leave = false;
        // Open wide while a formula is typed: one it held, or one begun.
        let names = self
            .formula
            .as_ref()
            .map(|(reads, _)| formula::names(reads))
            .unwrap_or_default();
        let opened = |e: &Edit, value: &str| {
            focused
                && !names.is_empty()
                && (formula::reads_a_name(&e.text) || formula::reads_a_name(value))
        };
        if opened(&e, &self.value) {
            formula::list_keys(&ctx, id, &mut e.text, &mut e.list, &names);
        }
        // Left: what was typed is taken, where it was changed; and where the
        // field is about to be taken away, what it refused is said.
        if !focused {
            let leaving = pending::leaving(&ctx, id);
            pending::done(&ctx, id);
            changed |= self.take_typed(&mut e);
            if leaving {
                self.say_left(&ctx, &e);
                leave = true;
            }
        }
        if focused {
            let (enter, escape) = ui.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                )
            });
            if escape {
                if filter && !e.text.is_empty() {
                    e.text.clear();
                } else if e.typed() || e.refused.is_some() {
                    e = Edit::of(&self.value);
                    select_all = true;
                } else {
                    leave = true;
                }
            }
            // Asked to finish, as before the job is saved: taken as Enter
            // takes it, and, where the field is about to go, let go.
            let asked = pending::asked(&ctx);
            if enter || asked.is_some() {
                changed |= self.take_typed(&mut e);
                select_all = true;
            }
            if asked == Some(true) {
                self.say_left(&ctx, &e);
                leave = true;
            }
        }
        if select_all && !leave {
            select_all_of(&ctx, id, &e.text);
        }

        // The size: as wide typed into as at rest.
        let font = self
            .font
            .clone()
            .unwrap_or_else(|| egui::TextStyle::Body.resolve(ui.style()));
        let width = self.width.unwrap_or(super::WIDTH);
        let height = ui
            .spacing()
            .interact_size
            .y
            .max(font.size + 2.0 * theme::SPACE_2);
        let size = egui::vec2(width.ceil(), height);
        let (_, space) = ui.allocate_space(size);
        let rect = egui::Align2::LEFT_CENTER.align_size_within_rect(size, space);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let frame_at = child.painter().add(egui::Shape::Noop);
        #[allow(clippy::cast_possible_truncation)]
        let pad = theme::SPACE_3 as i8;
        let hint = egui::RichText::new(&self.hint)
            .font(font.clone())
            .color(theme::egui_color(theme::text_4()));
        let wide_open = opened(&e, &self.value) && !leave;
        let mut r = if let (true, Some((reads, live))) = (wide_open, &self.formula) {
            let refused = e
                .refused
                .clone()
                .filter(|_| e.tried())
                .map(|(_, why)| (why, None));
            let mut text = std::mem::take(&mut e.text);
            let mut list = std::mem::take(&mut e.list);
            let first = formula::first_open(&ctx, id);
            let o = formula::open(
                ui,
                formula::Open {
                    id,
                    slot: rect,
                    text: &mut text,
                    list: &mut list,
                    names: &names,
                    unit_line: reads.unit_line(),
                    live: &**live,
                    refused,
                    mark: "",
                    unit: "",
                    font: font.clone(),
                },
            );
            e.text = text;
            e.list = list;
            // Tab puts a name in while the list is open, and goes on once it
            // is not.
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
            o.response
        } else {
            // The one place a line of text is typed into a text edit.
            #[allow(clippy::disallowed_methods)]
            child.add(
                egui::TextEdit::singleline(&mut e.text)
                    .id(id)
                    .font(font)
                    .hint_text(hint)
                    .text_color(theme::egui_color(theme::text_1()))
                    .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(pad, 0)))
                    .desired_width(rect.width())
                    .min_size(rect.size())
                    .vertical_align(egui::Align::Center)
                    .clip_text(true)
                    .return_key(None)
                    .event_filter(KEYS),
            )
        };
        let (pressed, down) = ctx.input(|i| (i.pointer.any_pressed(), i.pointer.any_down()));
        if pressed && !focused && r.is_pointer_button_down_on() {
            by_press = true;
        }
        if by_press && r.clicked() && !leave {
            select_all_of(&ctx, id, &e.text);
        }
        if by_press && !down {
            by_press = false;
        }
        ui.data_mut(|d| {
            if by_press {
                d.insert_temp(by_press_id, true);
            } else {
                d.remove_temp::<bool>(by_press_id);
            }
        });
        // A filter shows less as it is typed, and all again once Escape has
        // emptied it.
        if filter && e.text != self.value {
            changed |= self.take(&e.text).unwrap_or(false);
            e.from.clone_from(&e.text);
        }
        // The keyboard taken away as the field was drawn, by a click
        // elsewhere: what is typed is taken now, before anything drawn after
        // it reads what it is for.
        let has = ui.memory(|m| m.has_focus(id));
        if focused && !leave && !has {
            changed |= self.take_typed(&mut e);
        }
        if leave {
            ui.memory_mut(|m| m.surrender_focus(id));
        }
        let typing = has && !leave;
        if typing {
            pending::typing(&ctx, id, e.typed());
        } else {
            pending::done(&ctx, id);
        }
        // Kept while typed into, and while what was typed stands refused.
        let refused = e.refused.clone().filter(|_| !leave && e.tried());
        if !leave && (typing || e.typed() || refused.is_some()) {
            ui.data_mut(|d| d.insert_temp(id, e.clone()));
        } else {
            ui.data_mut(|d| d.remove_temp::<Edit>(id));
        }
        if changed {
            r.mark_changed();
        }
        if wide_open {
            // Said under the open field.
            return r;
        }
        child.painter().set(
            frame_at,
            look::shape(
                rect,
                look::State {
                    hovered: r.hovered() && !typing,
                    focused: typing,
                    wrong: refused.is_some(),
                },
            ),
        );
        if let Some((_, why)) = refused {
            say_line(
                ui,
                id,
                rect,
                lines,
                format!("{why}; still '{}'", self.value),
            );
        }
        typed::note_input(typed::Input::Text, id);
        r
    }
}
