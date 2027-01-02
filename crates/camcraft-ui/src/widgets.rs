//! The design system's components, for egui.
//!
//! Each follows a component in `design/system/components/`, named in its doc, and
//! takes its colours and sizes from `theme`. egui's own widgets already wear the
//! system through `theme::apply`; these are the ones egui has no equivalent for, or
//! whose look depends on more than one state (a primary button lightens on hover,
//! a selected tab carries an amber bar).

use eframe::egui;

use crate::help::{self, Help, Topic};
use crate::theme::{self, Tint};

/// The text size of controls at their default size, as `Button.jsx`, `Input.jsx`
/// and `Tabs.jsx` set it: a step under body text, so a row of controls reads
/// quieter than what it edits.
const CONTROL_TEXT: f32 = 13.0;
/// The text size of small controls and tags, as `Button.jsx` (sm) and `Tag.jsx`.
const SMALL_TEXT: f32 = theme::TEXT_SM;
/// The height of a tab, as `Tabs.jsx` gives it at its default size.
const TAB_HEIGHT: f32 = 34.0;
/// The height of a card's header row, as `Card.jsx`.
const CARD_HEADER: f32 = 32.0;
/// The size of a status dot: a square, never a circle, as `readme.md` gives it.
const DOT: f32 = 6.0;
/// The room a status dot takes in a row: a small spinner's, so one can stand in
/// for the other while something runs.
const DOT_SLOT: f32 = 10.0;
/// The size of an icon in a control.
const ICON: f32 = 16.0;

/// A Lucide icon, drawn from the bundled font (`assets/fonts/lucide-subset.ttf`).
/// Only these glyphs are in the font; see `assets/fonts/README.md` to add one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// Lucide's plus.
    Plus,
    /// Lucide's x.
    X,
    /// Lucide's chevron-up.
    ChevronUp,
    /// Lucide's chevron-down.
    ChevronDown,
    /// Lucide's chevron-right.
    ChevronRight,
    /// Lucide's copy.
    Copy,
    /// A bin, for deleting.
    Trash,
    /// Lucide's search.
    Search,
    /// Lucide's upload.
    Upload,
    /// Lucide's folder-plus.
    FolderPlus,
    /// Lucide's folder.
    Folder,
    /// Lucide's folder-input.
    FolderInput,
    /// Lucide's play.
    Play,
    /// Lucide's pause.
    Pause,
    /// Lucide's skip-back.
    SkipBack,
    /// Lucide's skip-forward.
    SkipForward,
    /// Lucide's step-back.
    StepBack,
    /// Lucide's step-forward.
    StepForward,
    /// Lucide's rewind.
    Rewind,
    /// Lucide's chevron-first.
    ChevronFirst,
    /// Lucide's chevron-last.
    ChevronLast,
    /// Lucide's mouse-pointer-click.
    MousePointerClick,
    /// Back to the default: Lucide's rotate-ccw.
    RotateCcw,
    /// Stop: Lucide's square.
    Square,
    /// The tree's pictures of what a row is: a
    /// variable, a named number to change: Lucide's sliders-horizontal
    /// (its variable, an x in brackets, read as text).
    Variable,
    /// A model: Lucide's box.
    Model,
    /// A stock: Lucide's brick-wall, told from a
    /// model's box at a glance.
    Stock,
    /// A layout, models laid on stock: Lucide's layout-dashboard.
    Layout,
    /// A setup, the stock on the machine with its work zero: Lucide's
    /// move-3d, three axes with arrowheads.
    Setup,
    /// An operation that clears, in levels: Lucide's layers.
    Clearing,
    /// One that finishes a surface: Lucide's mountain, a surface's peaks
    /// (its waves read as a sign).
    Finishing,
    /// One that follows an outline in 2D: Lucide's spline.
    Outline,
    /// One that makes a hole: Lucide's drill (its circle-dot read as a
    /// radio button).
    Holes,
    /// A machine: Lucide's factory.
    Machine,
    /// An NC program: Lucide's file-code.
    NcProgram,
    /// A fixture, a thing holding the work down: Lucide's pin.
    Fixture,
}

impl Icon {
    /// Its codepoint in Lucide's font.
    pub fn glyph(self) -> char {
        match self {
            Icon::Plus => '\u{e13d}',
            Icon::RotateCcw => '\u{e148}',
            Icon::Square => '\u{e167}',
            Icon::X => '\u{e1b2}',
            Icon::ChevronUp => '\u{e070}',
            Icon::ChevronDown => '\u{e06d}',
            Icon::ChevronRight => '\u{e06f}',
            Icon::Copy => '\u{e09e}',
            Icon::Trash => '\u{e18e}',
            Icon::Search => '\u{e151}',
            Icon::Upload => '\u{e19e}',
            Icon::FolderPlus => '\u{e0d9}',
            Icon::Folder => '\u{e0d7}',
            Icon::FolderInput => '\u{e334}',
            Icon::Play => '\u{e13c}',
            Icon::Pause => '\u{e12e}',
            Icon::SkipBack => '\u{e15f}',
            Icon::SkipForward => '\u{e160}',
            Icon::StepBack => '\u{e3e9}',
            Icon::StepForward => '\u{e3ea}',
            Icon::Rewind => '\u{e147}',
            Icon::ChevronFirst => '\u{e243}',
            Icon::ChevronLast => '\u{e244}',
            Icon::MousePointerClick => '\u{e120}',
            Icon::Variable => '\u{e29a}',
            Icon::Model => '\u{e061}',
            Icon::Stock => '\u{e581}',
            Icon::Layout => '\u{e1c1}',
            Icon::Setup => '\u{e2e5}',
            Icon::Clearing => '\u{e529}',
            Icon::Finishing => '\u{e231}',
            Icon::Outline => '\u{e38b}',
            Icon::Holes => '\u{e58d}',
            Icon::Machine => '\u{e29f}',
            Icon::NcProgram => '\u{e0c3}',
            Icon::Fixture => '\u{e259}',
        }
    }

    /// The icon as text, at `size`, to lay out or paint.
    pub fn text(self, size: f32) -> egui::RichText {
        egui::RichText::new(self.glyph().to_string()).size(size)
    }
}

/// How serious something is: the system's status colours, which double as the
/// toolpath palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// All is well.
    Ok,
    /// Something to look at.
    Warn,
    /// Something failed.
    Err,
}

impl Level {
    /// Its colour in the theme in use.
    pub fn color(self) -> egui::Color32 {
        theme::egui_color(match self {
            Level::Ok => theme::ok(),
            Level::Warn => theme::warn(),
            Level::Err => theme::err(),
        })
    }

    /// The word a diagnostic leads with, in the system's terminal casing.
    fn word(self) -> &'static str {
        match self {
            Level::Ok => "ok",
            Level::Warn => "warn",
            Level::Err => "ERROR",
        }
    }
}

/// A button's role, as `Button.jsx` gives them: one amber primary per view,
/// everything else secondary or ghost, danger only for what cannot be undone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// The one action a panel is for.
    Primary,
    /// Any other action.
    Secondary,
    /// A lesser action, with no edge of its own.
    Ghost,
    /// Deletes something or cannot be taken back.
    Danger,
}

/// A control's height: `--control-sm` in dense rows, `--control-md` in toolbars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// Small, for a row.
    Sm,
    /// The usual size.
    Md,
}

impl Size {
    fn height(self) -> f32 {
        match self {
            Size::Sm => theme::CONTROL_SM,
            Size::Md => theme::CONTROL_MD,
        }
    }

    fn text(self) -> f32 {
        match self {
            Size::Sm => SMALL_TEXT,
            Size::Md => CONTROL_TEXT,
        }
    }

    fn padding(self) -> f32 {
        match self {
            Size::Sm => theme::SPACE_3,
            Size::Md => theme::SPACE_4,
        }
    }
}

/// Text in IBM Plex Sans at 500, the weight of labels, tabs and buttons.
pub fn medium(text: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(text)
        .size(size)
        .family(egui::FontFamily::Name(theme::MEDIUM.into()))
}

/// Text in Fira Code: for numbers, identifiers, paths and anything a machine
/// reads, as `readme.md` puts it.
pub fn mono(text: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(text)
        .size(size)
        .family(egui::FontFamily::Monospace)
}

/// The small uppercase label over a card or a table's columns: 11 px, 500,
/// spread by `--tracking-wide`, in `--text-3`. `Card.jsx`'s header.
pub fn section_label(text: &str) -> egui::RichText {
    medium(text.to_uppercase(), theme::TEXT_XS)
        .extra_letter_spacing(theme::TEXT_XS * theme::TRACKING_WIDE)
        .color(theme::egui_color(theme::text_3()))
}

/// A section of a panel's form starting: a hairline across the panel with room
/// either side of it, its label, and a smaller gap before what is in it. The
/// first under a panel's tabs stands under their own line ([`section_starts`]).
pub fn section(ui: &mut egui::Ui, title: &str) {
    section_with(ui, title, |_| {});
}

/// As [`section`], with what `beside` draws at the right of its label.
pub fn section_with(ui: &mut egui::Ui, title: &str, beside: impl FnOnce(&mut egui::Ui)) {
    let first = ui
        .data(|d| d.get_temp::<f32>(starts_id()))
        .is_some_and(|y| (y - ui.cursor().min.y).abs() < 0.5);
    if !first {
        ui.add_space(theme::SPACE_4);
        let (line, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
        ui.painter().hline(
            line.x_range(),
            line.center().y,
            egui::Stroke::new(1.0, theme::egui_color(theme::border())),
        );
        ui.add_space(theme::SPACE_3);
    }
    ui.horizontal(|ui| {
        // What is beside the label no higher than its words.
        ui.spacing_mut().interact_size.y = 0.0;
        ui.label(section_label(title).color(theme::egui_color(theme::text_2())));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), beside);
    });
    ui.add_space(theme::SPACE_2);
}

fn starts_id() -> egui::Id {
    egui::Id::new("sections start")
}

/// Sections start here, under a line already drawn: one that is next draws
/// none of its own.
fn section_starts(ui: &egui::Ui) {
    let y = ui.cursor().min.y;
    ui.data_mut(|d| d.insert_temp(starts_id(), y));
}

/// How far a form's row is indented for each setting it hangs from.
const DEPENDENT_INDENT: f32 = 14.0;

/// How many settings the rows being drawn hang from ([`dependent`]).
fn dependent_depth(ui: &egui::Ui) -> usize {
    ui.data(|d| d.get_temp::<usize>(dependent_id()).unwrap_or(0))
}

fn dependent_id() -> egui::Id {
    egui::Id::new("dependent rows")
}

/// The rows `rows` draws, for settings that only count while the one above
/// them is `on`: drawn only then, and indented under it with a guide down
/// their left, so what each setting hangs from is seen. They nest: a setting
/// under one under another is indented twice. For any form's rows ([`row`],
/// [`Form::row`](crate::form::Form::row)), in its grid or a
/// form of their own under the box that gives them.
pub fn dependent<R>(
    ui: &mut egui::Ui,
    on: bool,
    rows: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    if !on {
        return None;
    }
    let depth = dependent_depth(ui);
    ui.data_mut(|d| d.insert_temp(dependent_id(), depth + 1));
    let out = rows(ui);
    ui.data_mut(|d| d.insert_temp(dependent_id(), depth));
    Some(out)
}

/// A row of a [`form`]: its label, `text`, in the accent and marked where
/// its setting is `changed` from its default, then what `add` puts beside
/// it, with `topic`'s help on hovering either. A row that hangs from others
/// ([`dependent`]) is indented under them, with a guide for each down the
/// row and half the gaps either side, so a run of them reads as one line.
///
/// Its number fields are named by its label, unless a form that knows
/// their setting has opened the row ([`crate::typed::row`]); why what
/// was typed into one is refused is said on a line under it.
fn form_row<R>(
    ui: &mut egui::Ui,
    text: &str,
    changed: bool,
    topic: &Topic,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    if crate::typed::is_open() {
        return form_row_open(ui, text, changed, topic, add);
    }
    let opens = crate::typed::Opens {
        key: Some(egui::Id::new(("row", text))),
        lines: true,
        ..Default::default()
    };
    crate::typed::row(opens, || form_row_open(ui, text, changed, topic, add)).0
}

/// [`form_row`], in the row opened for it.
fn form_row_open<R>(
    ui: &mut egui::Ui,
    text: &str,
    changed: bool,
    topic: &Topic,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    crate::typed::label_row(text);
    let depth = dependent_depth(ui);
    #[allow(clippy::cast_precision_loss)]
    let indent = depth as f32 * DEPENDENT_INDENT;
    let tint = if changed {
        theme::accent()
    } else {
        theme::text_3()
    };
    let column = label_column(ui);
    let label = ui.horizontal(|ui| {
        ui.add_space(indent);
        // Every label in one column, a long one on two lines.
        let room = column - indent;
        let label = ui
            .scope(|ui| {
                ui.set_max_width(room);
                let text = egui::RichText::new(text).color(theme::egui_color(tint));
                ui.add(egui::Label::new(text).wrap())
            })
            .inner;
        if changed {
            // A mark beside the label, so a setting changed is not told by
            // colour alone: in the gap between the columns where the label
            // fills its own, so it moves nothing.
            let at = label.rect.right_center() + egui::vec2(3.0 + DOT / 2.0, 0.0);
            ui.painter().rect_filled(
                egui::Rect::from_center_size(at, egui::Vec2::splat(DOT)),
                0.0,
                theme::egui_color(theme::accent()),
            );
        }
        label
    });
    // What has no room left in the row goes under it: a row never makes its
    // panel wider, which would move the view beside it. Not while the form is
    // first measured, when its columns have no width yet.
    let field = if ui.is_sizing_pass() {
        ui.horizontal(add)
    } else {
        ui.horizontal_wrapped(add)
    };
    let (label, field_rect) = (label.inner.rect, field.response.rect);
    if depth > 0 {
        let gap = ui.spacing().item_spacing.y.max(6.0) / 2.0;
        let (top, bottom) = (
            label.top().min(field_rect.top()) - gap,
            label.bottom().max(field_rect.bottom()) + gap,
        );
        let stroke = egui::Stroke::new(1.0, theme::egui_color(theme::border_strong()));
        for level in 0..depth {
            #[allow(clippy::cast_precision_loss)]
            let x = label.left() - indent + (level as f32 + 0.5) * DEPENDENT_INDENT - 2.0;
            ui.painter().vline(x.round() + 0.5, top..=bottom, stroke);
        }
    }
    // Laid over both once they are drawn, so it is hovered over the field's
    // own widgets too.
    // Not over a field keeping a formula while it is hovered: its hover is
    // the formula.
    let id = ui.id().with(("help", text));
    let own = crate::typed::take_own_hover();
    let over_own = ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| own.iter().any(|r| r.contains(p)));
    let area = if over_own {
        label
    } else {
        label.union(field_rect)
    };
    help::over(ui, area, id, topic);
    ui.end_row();
    for line in crate::typed::take_lines() {
        ui.label("");
        ui.add(egui::Label::new(error_text(line)).wrap());
        ui.end_row();
    }
    field.inner
}

/// The [`form`] of settings a box above it gives, drawn under it: its rows
/// hang from the box ([`dependent`]), as rows in one form hang from a row.
pub fn sub_form(ui: &mut egui::Ui, id: impl egui::AsIdSalt, body: impl FnOnce(&mut egui::Ui)) {
    dependent(ui, true, |ui| form(ui, id, body));
}

/// A key in a form: `--text-3`, as `KeyValue.jsx` sets its keys. For what is
/// only shown; a field that edits is labelled by [`row`], which gives it its
/// help.
pub fn key_label(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.label(hint_text(text))
}

/// A row of a [`form`]: `topic`'s label, then what `add` puts beside it, with
/// the help shown on hovering either.
pub fn row<R>(ui: &mut egui::Ui, topic: &Topic, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    row_as(ui, topic.title, topic, add)
}

/// As [`row_as`], for a setting that may differ from its default, `changed`:
/// then its label is amber and a ↺ ends the row ([`reset_button`]). What `add`
/// gives, and whether the ↺ was clicked. [`crate::form::Form`] says
/// which settings differ, and puts them back.
pub fn setting_row<R>(
    ui: &mut egui::Ui,
    text: &str,
    topic: &Topic,
    changed: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> (R, bool) {
    let mut reset = false;
    let out = form_row(ui, text, changed, topic, |ui| {
        let out = add(ui);
        if changed {
            reset = reset_button(ui).clicked();
        }
        out
    });
    (out, reset)
}

/// The ↺ that puts a setting back to its default. Tab passes it by, from
/// one input to the next.
pub fn reset_button(ui: &mut egui::Ui) -> egui::Response {
    let glyph = Icon::RotateCcw
        .text(SMALL_TEXT)
        .color(theme::egui_color(theme::accent()));
    ui.add(egui::Button::new(glyph).frame(false).sense(ASIDE))
        .on_hover_text("Back to the default")
}

/// What a button beside an input senses: a click, and not the keyboard, so
/// Tab goes from input to input past it (a ↺, a ×).
pub const ASIDE: egui::Sense = egui::Sense::CLICK;

/// As [`row`], labelled `text`.
pub fn row_as<R>(
    ui: &mut egui::Ui,
    text: &str,
    topic: &Topic,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    form_row(ui, text, false, topic, add)
}

/// Text that explains, quieter than what it explains: `--text-3`, as `readme.md`
/// gives everything but the value the reader compares.
pub fn hint_text(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).color(theme::egui_color(theme::text_3()))
}

/// [`hint_text`] on its own line, wrapped to the width there is, in the small
/// size: it is read once, and the rows it explains many times.
pub fn hint(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Label::new(hint_text(text).size(theme::TEXT_SM)).wrap())
}

/// Text that says something is wrong: `--err`.
pub fn error_text(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).color(Level::Err.color())
}

/// [`error_text`] on its own line, wrapped to the width there is.
pub fn error(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Label::new(error_text(text)).wrap())
}

/// How wide `text` is on one line in `font`, in points.
pub fn text_width(ui: &egui::Ui, text: &str, font: &egui::FontId) -> f32 {
    ui.ctx().fonts_mut(|f| {
        f.layout_no_wrap(text.to_string(), font.clone(), egui::Color32::WHITE)
            .size()
            .x
    })
}

/// What a dialog holds, as `Dialog.jsx`, in the window that holds it (an
/// `egui::Modal` wears the system's): its title over a hairline, `body`, and
/// under another hairline `footer`'s buttons on the right. They are laid out
/// from the right, so the answer goes in first and Cancel after it, on its left.
pub fn dialog<R>(
    ui: &mut egui::Ui,
    title: &str,
    body: impl FnOnce(&mut egui::Ui),
    footer: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.label(
        medium(title, theme::TEXT_BASE)
            .family(egui::FontFamily::Name(theme::SEMIBOLD.into()))
            .color(theme::egui_color(theme::text_1())),
    );
    ui.add_space(theme::SPACE_3);
    ui.separator();
    ui.add_space(theme::SPACE_3);
    body(ui);
    ui.add_space(theme::SPACE_4);
    ui.separator();
    ui.add_space(theme::SPACE_3);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), footer)
            .inner
    })
    .inner
}

/// How wide a form's labels are: the same in every form, so that the fields of
/// a panel's sections, and of its tabs, are one column. Room for all but the
/// longest labels, which take two lines.
const LABEL_COLUMN: f32 = 144.0;

/// The most of a form's width its labels take, and the least they are given,
/// where it is too narrow for [`LABEL_COLUMN`].
const LABEL_SHARE: f32 = 0.42;
const LEAST_LABELS: f32 = 112.0;

fn label_column_id() -> egui::Id {
    egui::Id::new("label column")
}

/// How wide the labels of the form being drawn are.
fn label_column(ui: &egui::Ui) -> f32 {
    ui.data(|d| d.get_temp(label_column_id()))
        .unwrap_or(LABEL_COLUMN)
}

/// A form: labels in a column on the left, their fields lined up on the right.
/// The column is one width in every form as wide ([`LABEL_COLUMN`]).
pub fn form(ui: &mut egui::Ui, id: impl egui::AsIdSalt, body: impl FnOnce(&mut egui::Ui)) {
    let column = (ui.available_width() * LABEL_SHARE)
        .clamp(LEAST_LABELS, LABEL_COLUMN)
        .round();
    let outer = ui.data_mut(|d| {
        let outer = d.get_temp::<f32>(label_column_id());
        d.insert_temp(label_column_id(), column);
        outer
    });
    egui::Grid::new(id)
        .num_columns(2)
        .spacing([theme::SPACE_4, theme::ROW_GAP])
        .min_col_width(column)
        .show(ui, body);
    // A form in another's row leaves the outer its own.
    ui.data_mut(|d| match outer {
        Some(w) => {
            d.insert_temp(label_column_id(), w);
        }
        None => d.remove::<f32>(label_column_id()),
    });
}

/// What is said of a [`form`]'s rows above, or done with them: in the column
/// of their fields, and no part of any row.
pub fn under_fields<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.label("");
    let out = ui.vertical(add).inner;
    ui.end_row();
    out
}

/// A break in a [`form`] between rows that have nothing to do with each
/// other: an empty row, as high as a grid's row at the least (a control's),
/// so with the rows' own gaps either side they stand 36 px apart, where the
/// rows of one thing stand [`theme::ROW_GAP`] apart.
pub fn form_break(ui: &mut egui::Ui) {
    ui.end_row();
}

/// The width a small window holds its contents to at the least, as
/// `Dialog.jsx` gives a dialog by default.
pub const WINDOW_WIDTH: f32 = 440.0;

/// The frame of a small window of settings, such as the app's own: the
/// window's look, with its contents padded from the edge as `Dialog.jsx`
/// pads a dialog's body, by `--space-5` all round.
pub fn window_frame(style: &egui::Style) -> egui::Frame {
    egui::Frame::window(style).inner_margin(theme::SPACE_5)
}

/// A button, as `Button.jsx`: sharp, flat, and shaded by state rather than
/// resized. Disabled, it fades to 40% with the rest of a disabled `Ui`.
pub fn button(
    ui: &mut egui::Ui,
    variant: Variant,
    size: Size,
    icon: Option<Icon>,
    label: &str,
) -> egui::Response {
    button_sensing(ui, variant, size, icon, label, egui::Sense::click())
}

/// [`button`], sensing `sense`.
fn button_sensing(
    ui: &mut egui::Ui,
    variant: Variant,
    size: Size,
    icon: Option<Icon>,
    label: &str,
    sense: egui::Sense,
) -> egui::Response {
    let (fill, text, stroke) = button_colors(variant);
    let icon_galley = icon.map(|i| galley(ui, i.text(ICON).color(text)));
    let label_galley =
        (!label.is_empty()).then(|| galley(ui, medium(label, size.text()).color(text)));
    let gap = if icon_galley.is_some() && label_galley.is_some() {
        6.0
    } else {
        0.0
    };
    let content = icon_galley.as_ref().map_or(0.0, |g| g.size().x)
        + gap
        + label_galley.as_ref().map_or(0.0, |g| g.size().x);
    let width = if label_galley.is_none() {
        size.height()
    } else {
        content + 2.0 * size.padding()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, size.height()), sense);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    if ui.is_rect_visible(rect) {
        let pressed = response.is_pointer_button_down_on();
        let hovered = response.hovered();
        let fill = match variant {
            // The accent lightens and darkens; everything else takes an overlay.
            Variant::Primary if pressed => theme::egui_color(theme::accent_press()),
            Variant::Primary if hovered => theme::egui_color(theme::accent_hover()),
            _ if pressed => overlay(fill, theme::press_overlay()),
            _ if hovered => overlay(fill, theme::hover_overlay()),
            _ => fill,
        };
        let radius = egui::CornerRadius::same(theme::RADIUS_SM);
        let painter = ui.painter();
        painter.rect(rect, radius, fill, stroke, egui::StrokeKind::Inside);
        let mut x = rect.center().x - content / 2.0;
        for galley in [icon_galley, label_galley].into_iter().flatten() {
            let at = egui::pos2(x, rect.center().y - galley.size().y / 2.0);
            x += galley.size().x + gap;
            painter.galley(at, galley, text);
        }
    }
    response
}

/// A square, icon-only ghost button, as `IconButton.jsx`, with its label as
/// the tooltip.
pub fn icon_button(ui: &mut egui::Ui, icon: Icon, label: &str) -> egui::Response {
    let response = button(ui, Variant::Ghost, Size::Sm, Some(icon), "");
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    response.on_hover_text(label)
}

/// An [`icon_button`] beside an input, that Tab passes by ([`ASIDE`]): the
/// × that takes a value or a formula out.
pub fn aside_icon_button(ui: &mut egui::Ui, icon: Icon, label: &str) -> egui::Response {
    let response = button_sensing(ui, Variant::Ghost, Size::Sm, Some(icon), "", ASIDE);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    response.on_hover_text(label)
}

fn button_colors(variant: Variant) -> (egui::Color32, egui::Color32, egui::Stroke) {
    let hairline = |c| egui::Stroke::new(1.0, c);
    match variant {
        // Its words in whichever of the page's colour and the text's reads
        // on the theme's accent (decision 0098).
        Variant::Primary => (
            theme::egui_color(theme::accent()),
            theme::egui_color(crate::on::words_on(&theme::palette(), theme::accent())),
            egui::Stroke::NONE,
        ),
        Variant::Secondary => (
            theme::egui_color(theme::surface_3()),
            theme::egui_color(theme::text_1()),
            hairline(theme::egui_color(theme::border_strong())),
        ),
        Variant::Ghost => (
            egui::Color32::TRANSPARENT,
            theme::egui_color(theme::text_2()),
            egui::Stroke::NONE,
        ),
        Variant::Danger => (
            theme::err_subtle().color(),
            theme::egui_color(theme::err()),
            hairline(
                Tint {
                    rgb: theme::err(),
                    alpha: 0.3,
                }
                .color(),
            ),
        ),
    }
}

/// `tint` over `fill`, which may itself be see-through.
fn overlay(fill: egui::Color32, tint: Tint) -> egui::Color32 {
    if fill.a() == 0 {
        tint.color()
    } else {
        let [r, g, b, _] = fill.to_srgba_unmultiplied();
        let [r, g, b] = tint.over([r, g, b]);
        egui::Color32::from_rgba_unmultiplied(r, g, b, fill.a())
    }
}

/// An outlined identifier in mono, as `Tag.jsx`: a tool number, a file, a
/// preset's role.
pub fn tag(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let galley = galley(
        ui,
        mono(text, SMALL_TEXT).color(theme::egui_color(theme::text_2())),
    );
    let size = egui::vec2(galley.size().x + 12.0, 20.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_stroke(
        rect,
        theme::RADIUS_SM,
        egui::Stroke::new(1.0, theme::egui_color(theme::border_strong())),
        egui::StrokeKind::Inside,
    );
    painter.galley(
        rect.center() - galley.size() / 2.0,
        galley,
        theme::egui_color(theme::text_2()),
    );
    response
}

/// A status dot, as `readme.md` gives it: a 6 px square in a status colour,
/// hollow when there is no result to show or the one there is out of date.
pub fn status_dot(ui: &mut egui::Ui, color: egui::Color32, filled: bool) -> egui::Response {
    let (slot, response) =
        ui.allocate_exact_size(egui::vec2(DOT_SLOT, DOT_SLOT), egui::Sense::hover());
    let rect = egui::Rect::from_center_size(slot.center(), egui::vec2(DOT, DOT));
    if filled {
        ui.painter().rect_filled(rect, 0.0, color);
    } else {
        ui.painter().rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.25, color),
            egui::StrokeKind::Inside,
        );
    }
    response
}

/// How long since `since`, as a person reads it: seconds under a minute, then
/// minutes and seconds.
pub fn elapsed(since: std::time::Instant) -> String {
    let s = since.elapsed().as_secs();
    if s < 60 {
        format!("{s} s")
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// One structured finding, as `Diagnostic.jsx`: a 2 px edge in the level's
/// colour on a card, the level in mono, then the message. `actions` go on the
/// right: the buttons that answer it, when it asks something. They are laid
/// first, and the message wraps in the room left of them, so a long one never
/// runs under them.
pub fn diagnostic(
    ui: &mut egui::Ui,
    level: Level,
    message: &str,
    actions: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let frame = egui::Frame::new()
        .fill(theme::egui_color(theme::surface_2()))
        .stroke(egui::Stroke::new(1.0, theme::egui_color(theme::border())))
        .corner_radius(theme::RADIUS_SM)
        .inner_margin(egui::Margin::symmetric(12, 6));
    let response = frame
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [48.0, 18.0],
                    egui::Label::new(mono(level.word(), theme::TEXT_XS).color(level.color())),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    actions(ui);
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(message)
                                    .color(theme::egui_color(theme::text_1())),
                            )
                            .wrap(),
                        );
                    });
                });
            });
        })
        .response;
    let r = response.rect;
    ui.painter().rect_filled(
        egui::Rect::from_min_max(r.min, egui::pos2(r.min.x + 2.0, r.max.y)),
        egui::CornerRadius {
            nw: theme::RADIUS_SM,
            sw: theme::RADIUS_SM,
            ne: 0,
            se: 0,
        },
        level.color(),
    );
    response
}

/// A row of a list: the selected one on `--accent-subtle` with an amber edge,
/// the one under the pointer on `--hover-overlay`.
pub fn list_row_background(ui: &egui::Ui, rect: egui::Rect, selected: bool, hovered: bool) {
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, theme::RADIUS_SM, theme::accent_subtle().color());
        painter.rect_filled(
            egui::Rect::from_min_max(rect.min, egui::pos2(rect.min.x + 2.0, rect.max.y)),
            0.0,
            theme::egui_color(theme::accent()),
        );
    } else if hovered {
        painter.rect_filled(rect, theme::RADIUS_SM, theme::hover_overlay().color());
    }
}

/// What is being dragged, named in `font` by the pointer and over everything, on
/// a raised surface as an open menu is.
pub fn drag_label(ctx: &egui::Context, text: &str, font: egui::FontId) {
    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    drag_label_marked(ctx, (text, font), (false, None), None);
}

/// [`drag_label`], marked: with a small + at its top right where a copy is
/// dropped (`copy`), and under it, quiet and in the error colour, why the
/// place under the pointer will not take it (`refused`). Sets no cursor:
/// the caller says what letting go would do.
///
/// Given `clear`, the row under the pointer and the space it may stand in,
/// it stands clear of that row, so the row stays readable: below it and to
/// the right of the pointer, or above it where there is no room below, and
/// moved left where there is none to the right (`clear_of`).
pub fn drag_label_marked(
    ctx: &egui::Context,
    (text, font): (&str, egui::FontId),
    (copy, refused): (bool, Option<&str>),
    clear: Option<(egui::Rect, egui::Rect)>,
) {
    let Some(at) = ctx.pointer_interact_pos() else {
        return;
    };
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::new("drag label"),
    ));
    let pad = egui::vec2(12.0, 6.0);
    let galley = painter.layout_no_wrap(
        text.to_string(),
        font.clone(),
        theme::egui_color(theme::text_1()),
    );
    let wrap = clear.map_or(320.0, |(_, space)| (space.width() - 24.0).max(160.0));
    let why = refused.map(|why| {
        painter.layout(
            why.to_string(),
            egui::FontId::new(font.size * 0.85, font.family.clone()),
            theme::egui_color(theme::err()),
            wrap,
        )
    });
    let label = galley.size() + pad;
    let under = why.as_ref().map(|g| g.size() + pad);
    let whole = egui::vec2(
        under.map_or(label.x, |u| u.x.max(label.x)),
        label.y + under.map_or(0.0, |u| u.y + 3.0),
    );
    let top_left = match clear {
        None => at + egui::vec2(12.0, 4.0),
        Some(clear) => clear_of(at, whole, clear),
    };
    let rect = egui::Rect::from_min_size(top_left, label);
    let raised = |r: egui::Rect| {
        painter.rect(
            r,
            theme::RADIUS_SM,
            theme::egui_color(theme::surface_raised()),
            egui::Stroke::new(1.0, theme::egui_color(theme::border_strong())),
            egui::StrokeKind::Inside,
        );
    };
    raised(rect);
    painter.galley(
        rect.min + egui::vec2(6.0, 3.0),
        galley,
        theme::egui_color(theme::text_1()),
    );
    if copy {
        // A copy's mark, as a file manager puts on a file dropped as a copy.
        let centre = rect.right_top();
        painter.circle_filled(centre, 6.5, theme::egui_color(theme::accent()));
        let (w, c) = (3.5, theme::egui_color(theme::bg()));
        let stroke = egui::Stroke::new(1.5, c);
        painter.hline(centre.x - w..=centre.x + w, centre.y, stroke);
        painter.vline(centre.x, centre.y - w..=centre.y + w, stroke);
    }
    if let (Some(galley), Some(size)) = (why, under) {
        let below = egui::Rect::from_min_size(rect.left_bottom() + egui::vec2(0.0, 3.0), size);
        raised(below);
        painter.galley(
            below.min + egui::vec2(6.0, 3.0),
            galley,
            theme::egui_color(theme::err()),
        );
    }
}

/// Where a carried label of size `whole` stands, its top left, with the
/// pointer at `at`, clear of `row` and inside `space` where it can be:
/// below the row and right of the pointer, above the row where there is no
/// room below, moved left, as little as it must, where there is no room to
/// the right.
fn clear_of(
    at: egui::Pos2,
    whole: egui::Vec2,
    (row, space): (egui::Rect, egui::Rect),
) -> egui::Pos2 {
    let x = (at.x + 12.0).min(space.right() - whole.x).max(space.left());
    let y = if row.bottom() + 4.0 + whole.y <= space.bottom() {
        row.bottom() + 4.0
    } else {
        row.top() - 4.0 - whole.y
    };
    egui::pos2(x, y)
}

/// One tab in [`tabs`].
pub struct Tab<'a> {
    /// Its name.
    pub label: &'a str,
    /// Shown after the label in mono, as `Tabs.jsx` shows a count.
    pub count: Option<usize>,
    /// Something inside needs attention: an error dot after the label, so a
    /// problem on a tab not showing is still seen.
    pub flagged: bool,
}

impl<'a> Tab<'a> {
    /// A tab named `label`, with no count and no mark.
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            count: None,
            flagged: false,
        }
    }

    /// With `n` after its label.
    pub fn count(mut self, n: usize) -> Self {
        self.count = Some(n);
        self
    }

    /// With a mark beside it where `flagged`: something in it wants a look.
    pub fn flagged(mut self, flagged: bool) -> Self {
        self.flagged = flagged;
        self
    }
}

/// Underline tabs, as `Tabs.jsx`: a hairline under the row, and a 2 px amber
/// bar under the tab showing. Returns whether the selection changed.
pub fn tabs(ui: &mut egui::Ui, selected: &mut usize, tabs: &[Tab<'_>]) -> bool {
    let mut changed = false;
    let top = ui.cursor().min.y;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, tab) in tabs.iter().enumerate() {
            ui.scope(|ui| {
                let on = *selected == i;
                // The tab showing in heavier words, the room for them kept
                // whichever shows, so choosing one moves none.
                let heavy = text_galley(ui, tab.label, CONTROL_TEXT, theme::SEMIBOLD);
                let plain = galley(ui, medium(tab.label, CONTROL_TEXT));
                let room = heavy.size().x.max(plain.size().x);
                let label = if on { heavy } else { plain };
                let count = tab
                    .count
                    .map(|n| galley(ui, mono(n.to_string(), theme::TEXT_XS)));
                let extra = count.as_ref().map_or(0.0, |g| 6.0 + g.size().x)
                    + if tab.flagged { 6.0 + DOT } else { 0.0 };
                let width = room + extra + 2.0 * theme::SPACE_4;
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(width, TAB_HEIGHT), egui::Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        true,
                        on,
                        tab.label,
                    )
                });
                // A tab, which shows what is under it: no value of anything.
                ui.ctx().accesskit_node_builder(response.id, |b| {
                    b.set_role(egui::accesskit::Role::Tab);
                });
                if response.clicked() && !on {
                    *selected = i;
                    changed = true;
                }
                let text = theme::egui_color(if on {
                    theme::text_1()
                } else if response.hovered() {
                    theme::text_2()
                } else {
                    theme::text_3()
                });
                let painter = ui.painter();
                let mut x = rect.left() + theme::SPACE_4;
                let mid = rect.center().y;
                painter.galley(egui::pos2(x, mid - label.size().y / 2.0), label, text);
                x += room;
                if let Some(g) = count {
                    x += 6.0;
                    let w = g.size().x;
                    painter.galley(
                        egui::pos2(x, mid - g.size().y / 2.0),
                        g,
                        theme::egui_color(theme::text_4()),
                    );
                    x += w;
                }
                if tab.flagged {
                    x += 6.0;
                    painter.rect_filled(
                        egui::Rect::from_min_size(
                            egui::pos2(x, mid - DOT / 2.0),
                            egui::vec2(DOT, DOT),
                        ),
                        0.0,
                        Level::Err.color(),
                    );
                }
                if on {
                    painter.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(rect.left(), rect.bottom() - 2.0),
                            rect.right_bottom(),
                        ),
                        0.0,
                        theme::egui_color(theme::accent()),
                    );
                }
            });
        }
    });
    // The hairline under the whole row, under the amber bar.
    let rect = ui.max_rect();
    let y = top + TAB_HEIGHT - 0.5;
    ui.painter().with_clip_rect(ui.clip_rect()).line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        egui::Stroke::new(1.0, theme::egui_color(theme::border())),
    );
    changed
}

/// [`tabs`] whose choice is remembered under `id` from frame to frame, starting
/// on tab `first`, with space after them: the one showing. `wanted` is shown the
/// frame it is first given, as when picking in the view starts and the tab that
/// lists what is picked must be in sight; after that the person may still choose
/// another, and the caller stops what wanted it.
pub fn remembered_tabs(
    ui: &mut egui::Ui,
    id: egui::Id,
    list: &[Tab<'_>],
    first: usize,
    wanted: Option<usize>,
) -> usize {
    let asked = id.with("wanted");
    let before = ui.data(|d| d.get_temp::<Option<usize>>(asked)).flatten();
    let mut page = wanted
        .filter(|w| before != Some(*w))
        .or_else(|| ui.data(|d| d.get_temp::<usize>(id)))
        .unwrap_or(first)
        .min(list.len().saturating_sub(1));
    let was = page;
    tabs(ui, &mut page, list);
    ui.data_mut(|d| {
        d.insert_temp(id, page);
        d.insert_temp(asked, wanted);
    });
    ui.add_space(theme::SPACE_4);
    section_starts(ui);
    // Another tab chosen while a field of this one is typed into: this one
    // is drawn once more, for the field to take what is typed and let the
    // keyboard go, and the one chosen shows from the next frame.
    if page != was && crate::field::pending::under_way(ui.ctx()) {
        crate::field::pending::finish(ui.ctx(), true);
        ui.ctx().request_repaint();
        return was;
    }
    page
}

/// A card, as `Card.jsx`: `--surface-2` on the panel, a hairline border, and an
/// optional header row with an uppercase title and actions on the right.
pub fn card<R>(
    ui: &mut egui::Ui,
    title: Option<&str>,
    actions: impl FnOnce(&mut egui::Ui),
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    card_titled(ui, title.map(|t| (t, None)), actions, body)
}

/// A [`card`] for something the person edits, titled by `topic`, whose help
/// its title shows on hover.
pub fn topic_card<R>(
    ui: &mut egui::Ui,
    topic: &Topic,
    actions: impl FnOnce(&mut egui::Ui),
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    card_titled(ui, Some((topic.title, Some(topic))), actions, body)
}

/// A [`card`] titled `title`, whose help, where it has some, `topic`, its
/// title shows on hover.
pub fn card_helped<R>(
    ui: &mut egui::Ui,
    title: &str,
    topic: Option<&Topic>,
    actions: impl FnOnce(&mut egui::Ui),
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    card_titled(ui, Some((title, topic)), actions, body)
}

fn card_titled<R>(
    ui: &mut egui::Ui,
    title: Option<(&str, Option<&Topic>)>,
    actions: impl FnOnce(&mut egui::Ui),
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::Frame::new()
        .fill(theme::egui_color(theme::surface_2()))
        .stroke(egui::Stroke::new(1.0, theme::egui_color(theme::border())))
        .corner_radius(theme::RADIUS_SM)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if let Some((title, topic)) = title {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), CARD_HEADER),
                    egui::Sense::hover(),
                );
                let mut header = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect.shrink2(egui::vec2(12.0, 0.0)))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let label = header.label(section_label(title));
                if let Some(topic) = topic {
                    label.help(topic);
                }
                header.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions);
                ui.painter().hline(
                    rect.x_range(),
                    rect.bottom() - 0.5,
                    egui::Stroke::new(1.0, theme::egui_color(theme::border())),
                );
            }
            egui::Frame::new()
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    body(ui)
                })
                .inner
        })
        .inner
}

/// The CAD grid, the only texture the system allows: 24 px lines at 4% white,
/// every fourth at 8%, behind viewport-like areas.
pub fn grid_background(painter: &egui::Painter, rect: egui::Rect) {
    let minor = egui::Stroke::new(1.0, theme::grid_line().color());
    let major = egui::Stroke::new(1.0, theme::grid_line_major().color());
    let step = theme::GRID_SIZE;
    let mut i = 0_u32;
    let mut x = rect.left();
    while x <= rect.right() {
        painter.vline(
            x,
            rect.y_range(),
            if i.is_multiple_of(4) { major } else { minor },
        );
        x += step;
        i += 1;
    }
    i = 0;
    let mut y = rect.top();
    while y <= rect.bottom() {
        painter.hline(
            rect.x_range(),
            y,
            if i.is_multiple_of(4) { major } else { minor },
        );
        y += step;
        i += 1;
    }
}

/// What an empty list shows instead of nothing: a 20 px icon, what is missing,
/// and the buttons that fill it.
pub fn empty_state(
    ui: &mut egui::Ui,
    icon: Icon,
    title: &str,
    detail: &str,
    actions: impl FnOnce(&mut egui::Ui),
) {
    ui.vertical_centered(|ui| {
        ui.add_space(theme::SPACE_6 * 2.0);
        ui.label(icon.text(20.0).color(theme::egui_color(theme::text_4())));
        ui.add_space(theme::SPACE_3);
        ui.label(medium(title, theme::TEXT_BASE).color(theme::egui_color(theme::text_1())));
        ui.label(hint_text(detail));
        ui.add_space(theme::SPACE_4);
        ui.horizontal(|ui| {
            // Centre the buttons: egui cannot centre a horizontal row itself.
            let id = ui.id().with("empty-actions-width");
            let width: f32 = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(0.0);
            ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
            let start = ui.cursor().min.x;
            actions(ui);
            let used = ui.min_rect().right() - start;
            ui.ctx().data_mut(|d| d.insert_temp(id, used));
        });
    });
}

/// `text` on one line at `size`, in the named font `family` (as
/// [`theme::SEMIBOLD`]), or the body's where it is empty or not loaded yet
/// (before the theme's fonts are, as in a bare test): to paint, its colour
/// given when it is.
pub fn text_galley(
    ui: &egui::Ui,
    text: &str,
    size: f32,
    family: &str,
) -> std::sync::Arc<egui::Galley> {
    let mut rich = egui::RichText::new(text).size(size);
    let named = egui::FontFamily::Name(family.into());
    if !family.is_empty() && ui.fonts(|f| f.definitions().families.contains_key(&named)) {
        rich = rich.family(named);
    }
    galley(ui, rich)
}

/// A button that stays lit while what it stands for is on, a window open or
/// a job shown (decision 0098): lit, it is tinted and edged in the accent,
/// its words heavier and the strongest; not, its words are quiet, with no
/// frame, or on `frame` with a hairline where it is given (over the view).
/// As wide as its heavier words, so lighting it moves nothing; across its
/// column in a list that lays its items so. Words at `size`.
pub fn lit_button(
    ui: &mut egui::Ui,
    on: bool,
    text: &str,
    size: f32,
    frame: Option<egui::Color32>,
) -> egui::Response {
    use crate::on as lit;
    let heavy = text_galley(ui, text, size, theme::SEMIBOLD);
    let plain = text_galley(ui, text, size, "");
    let pad = theme::SPACE_3;
    let words = heavy.size().x.max(plain.size().x);
    let mut width = words + 2.0 * pad;
    if ui.layout().horizontal_justify() {
        width = width.max(ui.available_width());
    }
    let height = (heavy.size().y + 2.0 * theme::SPACE_1).max(ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), on, text)
    });
    if ui.is_rect_visible(rect) {
        let p = theme::palette();
        let ground = p.surface_1;
        let radius = egui::CornerRadius::same(theme::RADIUS_SM);
        let painter = ui.painter();
        let (galley, color) = if on {
            let (_, words) = lit::lit(&p, ground);
            if let Some(fill) = frame {
                painter.rect_filled(rect, radius, fill);
            }
            painter.rect(
                rect,
                radius,
                p.selection().color(),
                egui::Stroke::new(1.0, theme::egui_color(lit::fill(&p))),
                egui::StrokeKind::Inside,
            );
            (heavy, words)
        } else {
            if let Some(fill) = frame {
                painter.rect(
                    rect,
                    radius,
                    fill,
                    egui::Stroke::new(1.0, theme::egui_color(p.border)),
                    egui::StrokeKind::Inside,
                );
            }
            (plain, lit::unlit(&p, ground))
        };
        let shade = if !ui.is_enabled() {
            // It cannot be pressed: no hover or press shows on it.
            None
        } else if response.is_pointer_button_down_on() {
            Some(p.press_overlay())
        } else if response.hovered() {
            Some(p.hover_overlay())
        } else {
            None
        };
        if let Some(tint) = shade {
            painter.rect_filled(rect, radius, tint.color());
        }
        let x = if ui.layout().horizontal_justify() {
            rect.left() + pad
        } else {
            rect.center().x - galley.size().x / 2.0
        };
        let at = egui::pos2(x, rect.center().y - galley.size().y / 2.0);
        painter.galley(at, galley, theme::egui_color(color));
    }
    response
}

/// `text` laid out on one line, to paint.
fn galley(ui: &egui::Ui, text: egui::RichText) -> std::sync::Arc<egui::Galley> {
    egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    )
}

#[cfg(test)]
mod tests_label {
    use eframe::egui;

    use super::clear_of;

    /// A carried label stands clear of the row under the pointer: below it
    /// and right of the pointer, above it at the foot of the space, moved
    /// left just enough at its right edge; never over the row.
    #[test]
    fn a_carried_label_stands_clear_of_the_row() {
        let space = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(320.0, 600.0));
        let row = |y: f32| egui::Rect::from_x_y_ranges(0.0..=320.0, y..=y + 24.0);
        let whole = egui::vec2(80.0, 40.0);
        let over = |at: egui::Pos2, r: egui::Rect| {
            let label = egui::Rect::from_min_size(clear_of(at, whole, (r, space)), whole);
            assert!(!label.intersects(r), "{label:?} over {r:?}");
            label
        };
        let label = over(egui::pos2(60.0, 112.0), row(100.0));
        assert_eq!(
            label.min,
            egui::pos2(72.0, 128.0),
            "below, right of the pointer"
        );
        let label = over(egui::pos2(60.0, 580.0), row(570.0));
        assert!(label.max.y <= 570.0, "above, at the foot");
        let label = over(egui::pos2(300.0, 112.0), row(100.0));
        assert!(
            (label.max.x - space.right()).abs() < 1e-3,
            "moved left just enough"
        );
    }
}
