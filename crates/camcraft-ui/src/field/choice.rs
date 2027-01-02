//! The inputs that choose rather than type, one way each, every one with the
//! ring every control has where the keyboard is
//! ([`super::look::paint_focus_ring`]) and Tab coming to it where it stands
//! in its form:
//!
//! - A **select** ([`select`], or [`Select`] for a list with headings, words
//!   on hover or choices that cannot be taken) shows the one chosen. A
//!   click, or Space or Enter with the keyboard on it, drops its list; Up
//!   and Down go among its choices, Space or Enter takes one and closes it,
//!   Escape closes it, and the keyboard goes back to the select.
//! - A **segmented** control ([`segmented`]) shows a few side by side, the
//!   one chosen lit. Tab comes to the one chosen; Left and Right choose the
//!   one beside it.
//! - A **toggle** ([`toggle`]) is a box ticked or not; Space ticks it, as a
//!   click does.
//! - A value that may be **left out** ([`optional`]) is its field and a ×
//!   to leave it out; left out, quiet words say what is used without it, to
//!   click to give it.
//!
//! A yes, a no or neither said is a segmented of three, all in sight.

use eframe::egui;

use crate::theme;
use crate::typed::{self, Input};
use crate::widgets::{self, Icon};

/// One of `options`, each read as `name` gives it: the one chosen, and the
/// rest in a list that drops from it. The response is the select's,
/// changed when another is chosen.
pub fn select<T: Clone + PartialEq, W: Into<egui::WidgetText>>(
    ui: &mut egui::Ui,
    id: impl egui::AsId,
    value: &mut T,
    options: &[T],
    name: impl Fn(&T) -> W,
) -> egui::Response {
    let mut chosen = None;
    let mut response = Select::new(id, name(value)).show(ui, |list| {
        for option in options {
            if list.option(option == value, name(option)) {
                chosen = Some(option.clone());
            }
        }
    });
    if let Some(c) = chosen {
        *value = c;
        response.mark_changed();
    }
    response
}

/// A select whose list is made by hand ([`List`]), and laid out other than
/// as one starts: wider, or what it shows cut short.
pub struct Select {
    id: egui::Id,
    shown: egui::WidgetText,
    width: Option<f32>,
    truncate: bool,
}

impl Select {
    /// A select named `id`, showing `shown`.
    pub fn new(id: impl egui::AsId, shown: impl Into<egui::WidgetText>) -> Self {
        Self {
            id: egui::Id::new(id),
            shown: shown.into(),
            width: None,
            truncate: false,
        }
    }

    /// `width` wide, its list no narrower.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// What it shows cut short where it is too long for its width.
    pub fn truncate(mut self) -> Self {
        self.truncate = true;
        self
    }

    /// It, `add` making its list. The response is the select's, changed
    /// when a choice is taken.
    pub fn show(self, ui: &mut egui::Ui, add: impl FnOnce(&mut List<'_>)) -> egui::Response {
        let ctx = ui.ctx().clone();
        let state = ui.make_persistent_id(self.id).with("list-keys");
        // Whether its list was open, and the keyboard in it, last frame;
        // whether the keyboard was still to go in; the select's own id.
        let (was_open, had_keys, waiting, button): (bool, bool, bool, Option<egui::Id>) =
            ctx.data(|d| d.get_temp(state)).unwrap_or_default();
        // Dropped by the keyboard, the keyboard goes into it: when it
        // drops, or the frame after, the first being drawn unseen to size it
        // and having nothing the keyboard can be put on.
        let keys_in =
            (!was_open || waiting) && button.is_some_and(|b| ctx.memory(|m| m.has_focus(b)));
        // What it shows, its button around it, never wider than the room
        // its column has: cut short there, and whole on hover.
        let text = self.shown.text().to_string();
        let font = egui::TextStyle::Button.resolve(ui.style());
        let around = ui.spacing().icon_width
            + ui.spacing().icon_spacing
            + 2.0 * ui.spacing().button_padding.x;
        let needed = widgets::text_width(ui, &text, &font) + around;
        let room = ui.available_width();
        let (width, truncate) = match self.width {
            Some(w) if w > room => (Some(room), true),
            None if needed > room => (Some(room), true),
            // In a row, as wide as the fields above and below it at the least.
            None if typed::is_open() && !super::flag(ui, super::narrow_id()) => {
                (Some(needed.max(super::WIDTH).min(room)), self.truncate)
            }
            w => (w, self.truncate),
        };
        let cut = truncate && width.is_some_and(|w| needed > w);
        #[allow(clippy::disallowed_methods)]
        let mut combo = egui::ComboBox::from_id_salt(self.id)
            .selected_text(self.shown)
            // Tall enough for every heading and choice a list has.
            .height(480.0);
        if let Some(w) = width {
            combo = combo.width(w);
        }
        if truncate {
            combo = combo.truncate();
        }
        let shown = combo.show_ui(ui, |ui| {
            if let Some(w) = width {
                ui.set_min_width(w);
            }
            let mut list = List {
                ui,
                taken: false,
                options: Vec::new(),
            };
            add(&mut list);
            let has_keys = list.keys(keys_in);
            (list.taken, has_keys)
        });
        let mut response = shown.response;
        let button = response.id;
        let open = shown.inner.is_some();
        let (taken, has_keys) = shown.inner.unwrap_or_default();
        let waiting = keys_in && open && !has_keys;
        // Closed from the keyboard, by a choice or Escape: back to it.
        if (was_open && !open && had_keys) || (taken && has_keys) {
            ctx.memory_mut(|m| m.request_focus(button));
        }
        ctx.data_mut(|d| d.insert_temp(state, (open, has_keys, waiting, Some(button))));
        typed::note_input(Input::Select, response.id);
        if cut {
            response = response.on_hover_text(text);
        }
        if taken {
            response.mark_changed();
        }
        response
    }
}

/// The list a select drops: its choices, in order, with headings and words
/// among them.
pub struct List<'u> {
    ui: &'u mut egui::Ui,
    taken: bool,
    /// Each choice that may be taken, and whether it is the one chosen.
    options: Vec<(egui::Id, bool)>,
}

impl List<'_> {
    /// A choice, lit where it is the one `chosen`: whether it was taken now.
    pub fn option(&mut self, chosen: bool, name: impl Into<egui::WidgetText>) -> bool {
        self.option_said(chosen, name, "")
    }

    /// As [`List::option`], saying `why` under the pointer.
    pub fn option_said(
        &mut self,
        chosen: bool,
        name: impl Into<egui::WidgetText>,
        why: &str,
    ) -> bool {
        let name: egui::WidgetText = name.into();
        let mut r = widgets::lit_button(self.ui, chosen, name.text(), theme::TEXT_BASE, None);
        if !why.is_empty() {
            r = r.on_hover_text(why);
        }
        if self.ui.is_enabled() {
            self.options.push((r.id, chosen));
        }
        // Taken, the list closes, by a click or the keyboard alike.
        if r.clicked() {
            self.ui.close();
        }
        let taken = r.clicked() && !chosen;
        self.taken |= taken;
        taken
    }

    /// What `add` puts in, shown but not to be taken where not `ok`.
    pub fn enabled(&mut self, ok: bool, add: impl FnOnce(&mut List<'_>)) {
        let taken = &mut self.taken;
        let options = &mut self.options;
        self.ui.add_enabled_ui(ok, |ui| {
            let mut list = List {
                ui,
                taken: false,
                options: Vec::new(),
            };
            add(&mut list);
            *taken |= list.taken;
            options.extend(list.options);
        });
    }

    /// A heading over the choices after it.
    pub fn heading(&mut self, text: &str) {
        self.ui.add_space(theme::SPACE_3);
        self.ui.label(widgets::section_label(text));
        self.ui.add_space(theme::SPACE_1);
    }

    /// Quiet words among the choices: why there are none, say.
    pub fn note(&mut self, text: &str) {
        self.ui.label(widgets::hint_text(text));
    }

    /// Up and Down among its choices with the keyboard in it, and into it on
    /// the one chosen where `keys_in`. Whether the keyboard is in it: not
    /// where it was to go in and there was no choice to put it on.
    fn keys(&mut self, keys_in: bool) -> bool {
        let ui = &mut *self.ui;
        if keys_in {
            let at = self
                .options
                .iter()
                .find(|(_, chosen)| *chosen)
                .or(self.options.first());
            let Some((id, _)) = at else {
                return false;
            };
            ui.memory_mut(|m| m.request_focus(*id));
            return true;
        }
        let focused = ui.memory(|m| m.focused());
        let Some((k, &(id, _))) = self
            .options
            .iter()
            .enumerate()
            .find(|(_, (id, _))| Some(*id) == focused)
        else {
            return false;
        };
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
        let (up, down) = ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            )
        });
        let to = match (up, down) {
            (true, false) => k.checked_sub(1),
            (false, true) => Some(k + 1),
            _ => None,
        };
        if let Some((id, _)) = to.and_then(|t| self.options.get(t)) {
            ui.memory_mut(|m| m.request_focus(*id));
        }
        true
    }
}

/// The three answers to a yes-or-no fact that may be left unknown, for
/// [`segmented`]: every such row in the app reads the same.
pub const NOT_SURE_YES_NO: [(Option<bool>, &str); 3] =
    [(None, "Not sure"), (Some(true), "Yes"), (Some(false), "No")];

/// One of a few, all in sight side by side, the one chosen lit: each of
/// `options` a value and what it reads as. The response covers them all,
/// changed when another is chosen.
pub fn segmented<T: Clone + PartialEq>(
    ui: &mut egui::Ui,
    value: &mut T,
    options: &[(T, &str)],
) -> egui::Response {
    segmented_said(ui, value, options, |_| String::new())
}

/// As [`segmented`], each choice saying under the pointer what `why` gives
/// for it, where it gives anything.
pub fn segmented_said<T: Clone + PartialEq>(
    ui: &mut egui::Ui,
    value: &mut T,
    options: &[(T, &str)],
    why: impl Fn(&T) -> String,
) -> egui::Response {
    let was = value.clone();
    let base = ui.next_auto_id();
    // Each option as it reads chosen and not: as wide as the heavier, so
    // choosing one moves nothing.
    let galleys: Vec<_> = options
        .iter()
        .map(|(_, name)| {
            (
                widgets::text_galley(ui, name, SEGMENT_TEXT, theme::SEMIBOLD),
                widgets::text_galley(ui, name, SEGMENT_TEXT, ""),
            )
        })
        .collect();
    let widths: Vec<f32> = galleys
        .iter()
        .map(|(on, off)| on.size().x.max(off.size().x) + 2.0 * SEGMENT_PAD)
        .collect();
    let size = egui::vec2(
        widths.iter().sum::<f32>() + 2.0 * TRACK_INSET,
        theme::CONTROL_SM,
    );
    let (track, mut response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let mut ids = Vec::with_capacity(options.len());
    let mut pieces = Vec::with_capacity(options.len());
    let mut x = track.left() + TRACK_INSET;
    for (k, ((option, name), width)) in options.iter().zip(&widths).enumerate() {
        let rect = egui::Rect::from_min_size(
            egui::pos2(x, track.top() + TRACK_INSET),
            egui::vec2(*width, track.height() - 2.0 * TRACK_INSET),
        );
        x += width;
        let chosen = *value == *option;
        // Only the one chosen takes the keyboard from Tab: the arrows go
        // among the rest.
        let sense = if chosen {
            egui::Sense::click()
        } else {
            egui::Sense::CLICK
        };
        let mut r = ui.interact(rect, base.with(k), sense);
        r.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), chosen, *name)
        });
        let hover = why(option);
        if !hover.is_empty() {
            r = r.on_hover_text(hover);
        }
        if r.clicked() {
            *value = option.clone();
        }
        typed::note_input(Input::Segmented, r.id);
        ids.push(r.id);
        pieces.push((rect, r.hovered(), r.is_pointer_button_down_on()));
    }
    if ui.is_rect_visible(track) {
        let chosen: Vec<bool> = options.iter().map(|(o, _)| *value == *o).collect();
        paint_segmented(ui, track, &pieces, &chosen, galleys);
    }
    let focused = ui.memory(|m| m.focused());
    if let Some((k, &id)) = ids.iter().enumerate().find(|(_, id)| Some(**id) == focused) {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
        });
        let (left, right) = ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight),
            )
        });
        let to = match (left, right) {
            (true, false) => k.checked_sub(1),
            (false, true) => Some(k + 1),
            _ => None,
        };
        if let Some(t) = to
            && let (Some((option, _)), Some(id)) = (options.get(t), ids.get(t))
        {
            *value = option.clone();
            ui.memory_mut(|m| m.request_focus(*id));
        }
    }
    if *value != was {
        response.mark_changed();
    }
    response
}

/// A row of choices' words.
const SEGMENT_TEXT: f32 = theme::TEXT_BASE;
/// Between an option's words and its edges.
const SEGMENT_PAD: f32 = 8.0;
/// Between the track's edge and the pieces in it.
const TRACK_INSET: f32 = 2.0;

/// A row of choices drawn in `track` as one thing (decision 0098): a sunk
/// track with a hairline, the options flat in it with quiet words, the one
/// chosen a piece filled with the accent, its words heavier and the
/// strongest. Each piece's rect, whether the pointer is over it and whether
/// it is pressed; which is chosen; each option's words, heavy and not.
fn paint_segmented(
    ui: &egui::Ui,
    track: egui::Rect,
    pieces: &[(egui::Rect, bool, bool)],
    chosen: &[bool],
    galleys: Vec<(std::sync::Arc<egui::Galley>, std::sync::Arc<egui::Galley>)>,
) {
    use crate::on;
    let p = theme::palette();
    let painter = ui.painter();
    let radius = egui::CornerRadius::same(theme::RADIUS_SM);
    painter.rect(
        track,
        radius,
        theme::egui_color(on::track(&p)),
        egui::Stroke::new(1.0, theme::egui_color(p.border)),
        egui::StrokeKind::Inside,
    );
    let (fill, words) = on::filled(&p);
    let off = on::option_off(&p);
    for (((rect, hovered, pressed), is), (heavy, plain)) in pieces.iter().zip(chosen).zip(galleys) {
        let (galley, color) = if *is {
            painter.rect_filled(*rect, radius, theme::egui_color(fill));
            (heavy, words)
        } else {
            let shade = if *pressed {
                Some(p.press_overlay())
            } else if *hovered {
                Some(p.hover_overlay())
            } else {
                None
            };
            if let Some(tint) = shade {
                painter.rect_filled(*rect, radius, tint.color());
            }
            (plain, off)
        };
        let at = rect.center() - galley.size() / 2.0;
        painter.galley(at, galley, theme::egui_color(color));
    }
}

/// One of several choices of which any number may be on, lit where it is
/// `on`, in a row that wraps: a type a list is narrowed to. One that cannot
/// be `enabled` is there, faded, so that the rest stay in their places.
/// Clicked, the caller changes what it stands for.
pub fn chip(ui: &mut egui::Ui, on: bool, enabled: bool, text: &str) -> egui::Response {
    let ground = theme::egui_color(theme::surface_1());
    let heavy = widgets::text_galley(ui, text, theme::TEXT_SM, theme::SEMIBOLD);
    let plain = widgets::text_galley(ui, text, theme::TEXT_SM, "");
    let width = heavy.size().x.max(plain.size().x) + 2.0 * theme::SPACE_3;
    // Drawn in a place of its own, to fade alone: a wrapping row is asked for
    // its room first, or it would run on past the end.
    let size = egui::vec2(width.ceil(), theme::CONTROL_SM);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let mut place = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    if !enabled {
        place.disable();
    }
    let r = widgets::lit_button(&mut place, on, text, theme::TEXT_SM, Some(ground));
    typed::note_input(Input::Toggle, r.id);
    r
}

/// A box ticked for `on`, `text` beside it (decision 0098): ticked, the box
/// is filled with the accent and the tick drawn in the words that read on
/// it; not, it is an empty field's frame. Space ticks it, as a click does.
pub fn toggle(
    ui: &mut egui::Ui,
    on: &mut bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    let icon = ui.spacing().icon_width;
    let gap = ui.spacing().icon_spacing;
    let galley = text.into().into_galley(
        ui,
        Some(egui::TextWrapMode::Wrap),
        (ui.available_width() - icon - gap).max(0.0),
        egui::TextStyle::Button,
    );
    let size = egui::vec2(
        icon + gap + galley.size().x,
        galley.size().y.max(ui.spacing().interact_size.y),
    );
    let (rect, mut r) = ui.allocate_exact_size(size, egui::Sense::click());
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    let ticked = *on;
    r.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            ui.is_enabled(),
            ticked,
            galley.text(),
        )
    });
    if ui.is_rect_visible(rect) {
        let state = (r.hovered(), r.is_pointer_button_down_on());
        let at = egui::pos2(rect.left() + icon / 2.0, rect.center().y);
        paint_box(
            ui,
            egui::Rect::from_center_size(at, egui::vec2(icon, icon)),
            ticked,
            state,
        );
        let text_at = egui::pos2(
            rect.left() + icon + gap,
            rect.center().y - galley.size().y / 2.0,
        );
        ui.painter()
            .galley(text_at, galley, theme::egui_color(theme::text_1()));
    }
    typed::note_input(Input::Toggle, r.id);
    r
}

/// A toggle's box in `rect`: filled with the accent and ticked where
/// `ticked`, an empty field's frame where not; a shade over it while the
/// pointer is over it or presses it.
fn paint_box(ui: &egui::Ui, rect: egui::Rect, ticked: bool, (hovered, pressed): (bool, bool)) {
    use crate::on;
    let p = theme::palette();
    let painter = ui.painter();
    let radius = egui::CornerRadius::same(theme::RADIUS_SM);
    if ticked {
        let (fill, words) = on::filled(&p);
        painter.rect_filled(rect, radius, theme::egui_color(fill));
        let r = rect.shrink(3.0);
        painter.add(egui::Shape::line(
            vec![
                egui::pos2(r.left(), r.center().y + 0.5),
                egui::pos2(r.left() + r.width() * 0.38, r.bottom() - 0.5),
                egui::pos2(r.right(), r.top() + 0.5),
            ],
            egui::Stroke::new(1.75, theme::egui_color(words)),
        ));
    } else {
        painter.rect(
            rect,
            radius,
            theme::egui_color(p.surface_1),
            egui::Stroke::new(1.0, theme::egui_color(super::look::rest(&p))),
            egui::StrokeKind::Inside,
        );
    }
    let shade = if pressed {
        Some(p.press_overlay())
    } else if hovered {
        Some(p.hover_overlay())
    } else {
        None
    };
    if let Some(tint) = shade {
        painter.rect_filled(rect, radius, tint.color());
    }
}

#[cfg(any(test, feature = "testing"))]
thread_local! {
    /// What the last value that may be left out said it is without it
    /// ([`optional`]), for the tests to hold a row's words to its setting's.
    pub static ABSENT: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// A value that may be left out: `absent`, quiet, saying what is used
/// without it, to click to give it `default`; or its field, from `add`, and
/// a × to take it out again. In place of a box ticked beside every field.
pub fn optional<T>(
    ui: &mut egui::Ui,
    value: &mut Option<T>,
    default: T,
    absent: &str,
    add: impl FnOnce(&mut egui::Ui, &mut T),
) {
    #[cfg(any(test, feature = "testing"))]
    ABSENT.with(|a| *a.borrow_mut() = Some(absent.to_string()));
    let clear = if let Some(v) = value.as_mut() {
        // Its fields' menus offer to leave it out, as the × does.
        let ((), asked) = super::may_leave_out(ui, |ui| add(ui, v));
        let r = widgets::aside_icon_button(ui, Icon::X, &format!("clear: {absent}"));
        typed::note_input(Input::LeftOut, r.id);
        r.clicked() || asked
    } else {
        // `--text-4`, the quietest, as the system gives "not given".
        let r = ui
            .add(
                egui::Button::new(
                    egui::RichText::new(absent).color(theme::egui_color(theme::text_4())),
                )
                .frame(false),
            )
            .on_hover_text("Give it");
        typed::note_input(Input::LeftOut, r.id);
        if r.clicked() {
            *value = Some(default);
        }
        false
    };
    if clear {
        *value = None;
    }
}

/// As [`optional`], for a value a job file keeps as nought when it is left
/// out.
pub fn optional_positive(
    ui: &mut egui::Ui,
    value: &mut f64,
    default: f64,
    absent: &str,
    add: impl FnOnce(&mut egui::Ui, &mut f64),
) {
    let mut given = (*value > 0.0).then_some(*value);
    optional(ui, &mut given, default, absent, add);
    *value = given.unwrap_or(0.0);
}
