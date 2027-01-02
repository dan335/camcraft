//! Formulas in a field: what a form gives its fields so each may keep one
//! for its setting ([`Given`]); the field opened wide while a formula is
//! typed, the names it may read listed as they are typed and what it comes
//! to now under it ([`open`]); the field's menu ([`menu`]); and the popup
//! that makes a variable ([`making`]).
//!
//! A formula is only typed: nothing of it reaches the job until the field
//! is left or Enter is pressed, and then only where it can be worked out
//! ([`super::Number`]).

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use eframe::egui;

use camcraft_job::expr::{Amount, Expr};
use camcraft_job::quantity::Quantity;
use camcraft_job::{EXPRESSION_NAMES, LengthUnit, Variable, variable_name_fault};

use super::look;
use super::read::{Read, as_written, read};
use crate::{theme, widgets};

/// What a formula may read where it is typed, as the list under the field
/// offers it.
#[derive(Debug, Clone, PartialEq)]
pub struct Reads {
    /// The job's variables, each with what it comes to now.
    pub variables: Vec<(String, String)>,
    /// What else it may read, each with what it is: an operation's tool and
    /// its own settings, the tolerance.
    pub names: Vec<(String, String)>,
    /// The job's unit, which a number without one is in.
    pub unit: LengthUnit,
}

impl Reads {
    /// What a number without a unit is: "a number without a unit is
    /// millimetres".
    pub fn unit_line(&self) -> String {
        let unit = match self.unit {
            LengthUnit::Mm => "millimetres",
            LengthUnit::Inch => "inches",
        };
        format!("a number without a unit is {unit}, the job's unit")
    }

    /// Whether `name` is one it may read, or one the language gives.
    fn knows(&self, name: &str) -> bool {
        self.variables.iter().any(|(n, _)| n == name)
            || self.names.iter().any(|(n, _)| n == name)
            // An operation's: said by the formula's own reason where it
            // may not be read here.
            || EXPRESSION_NAMES.iter().any(|(n, _)| *n == name)
    }

    /// What variable `name` comes to, where it is one.
    pub fn variable(&self, name: &str) -> Option<&str> {
        self.variables
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// What a thing that keeps formulas says of them, for its form's fields:
/// which of its settings may keep one, what one comes to, and what a name
/// reads.
pub trait Owner {
    /// What the setting at `setting` measures, where it may keep a formula.
    fn keeps(&self, setting: &str) -> Option<Quantity>;
    /// What `text`, kept as the formula of the setting at `setting`, would
    /// put there: `None` where it waits for a tool; why where it cannot be
    /// worked out.
    fn tries(&self, setting: &str, text: &str) -> Result<Option<f64>, String>;
    /// What `name` reads in one of its formulas now.
    fn reads(&self, name: &str) -> Option<Amount>;
}

/// What a form gives the number fields drawn in it: each setting's formula,
/// why one cannot be worked out, what a formula may read, and what one
/// typed would come to; or, for a form of something that keeps none, why.
pub struct Given {
    /// Each setting's formula, by its place as the form names it.
    given: BTreeMap<String, String>,
    /// Why each that cannot be worked out cannot, by setting.
    faults: HashMap<String, String>,
    reads: Rc<Reads>,
    /// What the settings are of, where it keeps formulas.
    owner: Option<Rc<dyn Owner>>,
    /// Where the form's thing is in the owner (`transform.`).
    prefix: String,
    /// Whether the setting at a place differs from its default.
    differs: Rc<dyn Fn(&str) -> bool>,
    /// Why none of its settings keeps a formula, where none may.
    none: String,
    /// The type of the thing its form edits, for the tests.
    #[cfg(any(test, feature = "testing"))]
    of: &'static str,
}

impl Given {
    /// A form of a part of `owner`, at `prefix` in it, its settings'
    /// formulas `given` and the faults of those that cannot be worked out,
    /// as the form names them.
    pub fn new(
        owner: Rc<dyn Owner>,
        reads: Rc<Reads>,
        (given, faults): (BTreeMap<String, String>, HashMap<String, String>),
        prefix: &str,
        differs: Rc<dyn Fn(&str) -> bool>,
    ) -> Self {
        Self {
            given,
            faults,
            reads,
            owner: Some(owner),
            prefix: prefix.to_string(),
            differs,
            none: String::new(),
            #[cfg(any(test, feature = "testing"))]
            of: "",
        }
    }

    /// A form of something that keeps no formula, `why`.
    pub fn none(why: &str, differs: Rc<dyn Fn(&str) -> bool>) -> Self {
        Self {
            given: BTreeMap::new(),
            faults: HashMap::new(),
            reads: Rc::new(Reads {
                variables: Vec::new(),
                names: Vec::new(),
                unit: LengthUnit::Mm,
            }),
            owner: None,
            prefix: String::new(),
            differs,
            none: why.to_string(),
            #[cfg(any(test, feature = "testing"))]
            of: "",
        }
    }

    /// Where the form's thing is in the thing that keeps its formulas.
    #[cfg(any(test, feature = "testing"))]
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// The type of the thing its form edits.
    #[cfg(any(test, feature = "testing"))]
    pub fn of(&self) -> &'static str {
        self.of
    }

    /// Its form edits a `T`.
    #[cfg(any(test, feature = "testing"))]
    pub fn editing<T>(mut self) -> Self {
        self.of = std::any::type_name::<T>();
        self
    }

    /// What a formula of it may read.
    pub fn reads(&self) -> &Rc<Reads> {
        &self.reads
    }

    /// The formula `setting` keeps now: for several, named with commas, the
    /// first's.
    pub fn formula(&self, setting: &str) -> Option<&str> {
        self.given.get(first(setting)).map(String::as_str)
    }

    /// Why `setting`'s formula cannot be worked out, where it cannot.
    pub fn fault(&self, setting: &str) -> Option<&str> {
        self.faults.get(first(setting)).map(String::as_str)
    }

    /// Whether `setting` differs from its default.
    pub fn differs(&self, setting: &str) -> bool {
        (self.differs)(setting)
    }

    /// What `setting` measures where it may keep a formula, or why it may
    /// keep none: for several, named with commas, each must.
    pub fn keeps(&self, setting: &str) -> Result<Quantity, String> {
        let Some(owner) = &self.owner else {
            return Err(self.none.clone());
        };
        let mut quantity = None;
        for s in setting.split(',').map(str::trim) {
            if in_a_list(s) {
                return Err("a place in a list keeps no formula".into());
            }
            match owner.keeps(&format!("{}{s}", self.prefix)) {
                Some(q) => quantity = Some(q),
                None => return Err(format!("'{s}' keeps no formula")),
            }
        }
        quantity.ok_or_else(|| self.none.clone())
    }

    /// What `text`, kept as `setting`'s formula, would put there.
    pub fn tries(&self, setting: &str, text: &str) -> Result<Option<f64>, String> {
        match &self.owner {
            Some(owner) => owner.tries(&format!("{}{}", self.prefix, first(setting)), text),
            None => Err(self.none.clone()),
        }
    }

    /// What `name` reads in one of its formulas now.
    pub fn reads_now(&self, name: &str) -> Option<Amount> {
        self.owner.as_ref()?.reads(name)
    }
}

/// The first of settings named with commas.
fn first(setting: &str) -> &str {
    setting.split(',').next().unwrap_or(setting).trim()
}

/// Whether the setting at `path` is in a list of things (a setup's place, a
/// surface group): its place, which would name its formula, moves when one
/// before it is taken out.
fn in_a_list(path: &str) -> bool {
    let keys: Vec<&str> = path.split('.').collect();
    keys.iter()
        .rev()
        .skip(1)
        .any(|k| k.parse::<usize>().is_ok())
}

/// Each name `text` reads that is neither a variable nor anything it may
/// read: "there is no variable" for each.
pub fn unknown(text: &str, reads: &Reads) -> Vec<String> {
    let Ok(expr) = Expr::parse(&as_written(text)) else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for (name, _) in expr.names() {
        if !reads.knows(name) && !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
    }
    out
}

/// Why `unknown` names, none of them a variable, cannot be read.
pub fn no_such(unknown: &[String]) -> String {
    let quoted: Vec<String> = unknown.iter().map(|n| format!("'{n}'")).collect();
    match quoted.as_slice() {
        [one] => format!("there is no variable {one}"),
        _ => format!("there are no variables {}", quoted.join(", ")),
    }
}

/// Whether `text` reads a name, as far as it is typed: a word that is not a
/// number's unit.
pub fn reads_a_name(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        let c = chars.get(at).copied().unwrap_or(' ');
        if c.is_ascii_alphabetic() || c == '_' {
            let start = at;
            while chars.get(at).is_some_and(|c| is_name_char(*c)) {
                at += 1;
            }
            if !is_unit(&chars, start, at) {
                return true;
            }
        } else if c.is_ascii_digit() || c == '.' {
            // A number, and a unit written against it (`2in`).
            while chars
                .get(at)
                .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '.')
            {
                at += 1;
            }
        } else {
            at += 1;
        }
    }
    false
}

/// Whether the word from `start` to `end` of `chars` is a unit after a
/// number: `mm`, `cm`, `m`, `in`, `ft`, `deg`, a feed's `min`.
fn is_unit(chars: &[char], start: usize, end: usize) -> bool {
    let word: String = chars.get(start..end).unwrap_or_default().iter().collect();
    if !["mm", "cm", "m", "in", "ft", "deg", "min"].contains(&word.as_str()) {
        return false;
    }
    // After a number, or a feed's stroke (`in/min`), with spaces between.
    let before = chars
        .get(..start)
        .unwrap_or_default()
        .iter()
        .rev()
        .find(|c| !c.is_whitespace());
    before.is_some_and(|c| c.is_ascii_digit() || *c == '.' || *c == '/')
        && !chars
            .get(end..)
            .unwrap_or_default()
            .iter()
            .find(|c| !c.is_whitespace())
            .is_some_and(|c| *c == '(')
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '.'
}

/// The functions a formula may call, and what each does.
const FUNCTIONS: [(&str, &str); 17] = [
    ("min", "the least of several: min(a; b)"),
    ("max", "the most of several: max(a; b)"),
    ("abs", "without its sign"),
    ("round", "to the nearest whole number of the job's unit"),
    ("floor", "down to a whole number"),
    ("ceil", "up to a whole number"),
    ("roundto", "to the nearest step: roundto(a; 0.5)"),
    ("floorto", "down to a step: floorto(a; 0.5)"),
    ("ceilto", "up to a step: ceilto(a; 0.5)"),
    ("sqrt", "its square root"),
    ("pow", "to a power: pow(a; 2)"),
    ("sin", "the sine of an angle in radians"),
    ("cos", "the cosine of an angle in radians"),
    ("tan", "the tangent of an angle in radians"),
    ("asin", "the angle, in radians, of a sine"),
    ("acos", "the angle, in radians, of a cosine"),
    ("atan", "the angle, in radians, of a tangent"),
];

/// A name the list offers.
#[derive(Debug, Clone, PartialEq)]
pub struct Name {
    /// As it is written.
    pub name: String,
    /// What it is, or comes to.
    pub what: String,
    /// It is a function's: put in with its bracket.
    pub function: bool,
}

/// Every name a formula may read where `reads` says, in the order the list
/// offers them: the job's variables, what else it may read, the functions.
pub fn names(reads: &Reads) -> Vec<Name> {
    let name = |(n, what): &(String, String), function| Name {
        name: n.clone(),
        what: what.clone(),
        function,
    };
    reads
        .variables
        .iter()
        .map(|v| name(v, false))
        .chain(reads.names.iter().map(|v| name(v, false)))
        .chain(FUNCTIONS.iter().map(|(n, what)| Name {
            name: (*n).to_string(),
            what: (*what).to_string(),
            function: true,
        }))
        .collect()
}

/// The most names the list shows at once.
const SHOWN: usize = 8;

/// The name being typed in `text` before character `cursor`: where it
/// starts and itself. None where nothing is, or what is there is a
/// number's unit (`2in`).
pub fn word_at(text: &str, cursor: usize) -> Option<(usize, String)> {
    let chars: Vec<char> = text.chars().collect();
    let cursor = cursor.min(chars.len());
    let mut start = cursor;
    while start > 0 && chars.get(start - 1).is_some_and(|c| is_name_char(*c)) {
        start -= 1;
    }
    let word: String = chars.get(start..cursor)?.iter().collect();
    let first = word.chars().next()?;
    if !(first.is_ascii_alphabetic() || first == '_') || is_unit(&chars, start, cursor) {
        return None;
    }
    Some((start, word))
}

/// Those of `all` that `word` begins, then those it is in, as many as the
/// list shows.
fn matching(all: &[Name], word: &str) -> Vec<Name> {
    let word = word.strip_prefix("Math.").unwrap_or(word).to_lowercase();
    let lower = |n: &Name| n.name.to_lowercase();
    let begins = all.iter().filter(|n| lower(n).starts_with(&word));
    let within = all
        .iter()
        .filter(|n| !lower(n).starts_with(&word) && lower(n).contains(&word));
    begins.chain(within).take(SHOWN).cloned().collect()
}

/// The name list under a field while a formula is typed: which name is
/// chosen in it, and the word it was closed for, if it was.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct List {
    /// The place of the one chosen.
    pub chosen: usize,
    /// The word it was closed for by Escape, or by a name put in: it opens
    /// again once another is typed.
    pub closed_for: Option<String>,
}

/// What the list offers for `text` with the cursor at `cursor`: where the
/// word typed starts, and the names; none where it is closed, or where the
/// word is a name typed whole, which Enter would otherwise make the longer
/// one listed first.
fn offered(text: &str, cursor: usize, list: &List, all: &[Name]) -> Option<(usize, Vec<Name>)> {
    let (start, word) = word_at(text, cursor)?;
    if list.closed_for.as_deref() == Some(word.as_str()) {
        return None;
    }
    let names = matching(all, &word);
    let whole = match names.as_slice() {
        [one] => one.name == word,
        // A function typed whole still has its bracket to come.
        _ => all.iter().any(|n| n.name == word && !n.function),
    };
    (!whole && !names.is_empty()).then_some((start, names))
}

/// Where the cursor is in the text edit named `id`, counting characters.
fn cursor_of(ctx: &egui::Context, id: egui::Id, text: &str) -> usize {
    egui::TextEdit::load_state(ctx, id)
        .and_then(|s| s.cursor.char_range())
        .map_or(text.chars().count(), |r| r.primary.index.0)
}

/// Put the cursor of the text edit named `id` at character `at`.
pub fn put_cursor(ctx: &egui::Context, id: egui::Id, at: usize) {
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(at),
        )));
    state.store(ctx, id);
}

/// Put `name` in `text` in place of the word from `start` to `cursor`, a
/// function's with its bracket, the cursor after it; the list closed for
/// it, so Tab and Enter then do what they always do.
fn put_in(
    ctx: &egui::Context,
    id: egui::Id,
    text: &mut String,
    (start, cursor): (usize, usize),
    name: &Name,
    list: &mut List,
) {
    let chars: Vec<char> = text.chars().collect();
    let written = if name.function {
        format!("{}(", name.name)
    } else {
        name.name.clone()
    };
    let before: String = chars.get(..start).unwrap_or_default().iter().collect();
    let after: String = chars.get(cursor..).unwrap_or_default().iter().collect();
    *text = format!("{before}{written}{after}");
    put_cursor(ctx, id, start + written.chars().count());
    list.chosen = 0;
    list.closed_for = Some(name.name.clone());
}

/// Put `name` in `text` at the cursor of the text edit named `id`, as the
/// field's menu inserts a variable.
pub fn insert_at_cursor(ctx: &egui::Context, id: egui::Id, text: &mut String, name: &str) {
    let at = cursor_of(ctx, id, text);
    let chars: Vec<char> = text.chars().collect();
    let at = at.min(chars.len());
    let before: String = chars.get(..at).unwrap_or_default().iter().collect();
    let after: String = chars.get(at..).unwrap_or_default().iter().collect();
    *text = format!("{before}{name}{after}");
    put_cursor(ctx, id, at + name.chars().count());
}

/// The keys the name list takes, before the text edit named `id` sees them,
/// where it is open: Up and Down move in it, Tab or Enter put the chosen
/// name in, Escape closes it. Whether it was open.
pub fn list_keys(
    ctx: &egui::Context,
    id: egui::Id,
    text: &mut String,
    list: &mut List,
    all: &[Name],
) -> bool {
    let cursor = cursor_of(ctx, id, text);
    let Some((start, names)) = offered(text, cursor, list, all) else {
        list.chosen = 0;
        return false;
    };
    let last = names.len().saturating_sub(1);
    list.chosen = list.chosen.min(last);
    let (down, up, put, escape) = ctx.input_mut(|i| {
        let none = egui::Modifiers::NONE;
        (
            i.consume_key(none, egui::Key::ArrowDown),
            i.consume_key(none, egui::Key::ArrowUp),
            i.consume_key(none, egui::Key::Tab) | i.consume_key(none, egui::Key::Enter),
            i.consume_key(none, egui::Key::Escape),
        )
    });
    if down {
        list.chosen = if list.chosen >= last {
            0
        } else {
            list.chosen + 1
        };
    }
    if up {
        list.chosen = if list.chosen == 0 {
            last
        } else {
            list.chosen - 1
        };
    }
    if escape {
        list.closed_for = word_at(text, cursor).map(|(_, w)| w);
    } else if put && let Some(name) = names.get(list.chosen) {
        put_in(ctx, id, text, (start, cursor), name, list);
    }
    true
}

/// Whether the name list is open for the text edit named `id` holding
/// `text`.
pub fn list_open(ctx: &egui::Context, id: egui::Id, text: &str, list: &List, all: &[Name]) -> bool {
    offered(text, cursor_of(ctx, id, text), list, all).is_some()
}

/// What the text in an open field comes to now, as it is typed: a preview,
/// not a refusal.
#[derive(Debug, Clone, PartialEq)]
pub enum Live {
    /// What it comes to, with its unit.
    Comes(String),
    /// It cannot be worked out yet, and why: a tool not chosen.
    Waits(String),
    /// It cannot be worked out, and why.
    Cannot(String),
}

/// How wide an open field is at the least, where the panel has the room.
const WIDE: f32 = 320.0;

/// A field opened wide over its form while a formula is typed into it.
pub struct Open<'a> {
    /// The field's name, its text edit's.
    pub id: egui::Id,
    /// Where it is in the form: the open field lies over it, as tall.
    pub slot: egui::Rect,
    /// What is typed.
    pub text: &'a mut String,
    /// Its name list.
    pub list: &'a mut List,
    /// Every name it may read ([`names`]).
    pub names: &'a [Name],
    /// What a number without a unit is.
    pub unit_line: String,
    /// What the text comes to now.
    pub live: &'a dyn Fn(&str) -> Live,
    /// Why what is typed was refused, while it stands; and the one name it
    /// reads that is no variable, for a button to make it.
    pub refused: Option<(String, Option<String>)>,
    /// Its ƒ, quiet words before its text.
    pub mark: &'a str,
    /// Its unit, after its text.
    pub unit: &'a str,
    /// The text's font.
    pub font: egui::FontId,
}

/// What an open field did as it was drawn.
pub struct Opened {
    /// Its text edit's.
    pub response: egui::Response,
    /// Where it and what is under it are: a press there keeps the keyboard
    /// in it.
    pub rects: [egui::Rect; 2],
    /// Make it was clicked.
    pub make: bool,
}

impl Opened {
    /// Keep the keyboard in the open field named `id` through this frame:
    /// where a press landed on it or what is under it, and where it was
    /// drawn for the first time, which egui draws unseen and disabled to
    /// measure it, taking the keyboard away. A press anywhere else lets it
    /// go.
    pub fn keep_keyboard(&self, ui: &egui::Ui, id: egui::Id, first: bool) {
        let (pressed, inside) = ui.input(|i| {
            let pressed = i.pointer.any_pressed();
            let inside = i
                .pointer
                .press_origin()
                .is_some_and(|p| self.rects.iter().any(|k| k.contains(p)));
            (pressed, inside)
        });
        if ((pressed && inside) || (first && !pressed)) && !ui.memory(|m| m.has_focus(id)) {
            ui.memory_mut(|m| m.request_focus(id));
        }
    }
}

/// Whether the open field named `id` is about to be drawn for the first
/// time ([`Opened::keep_keyboard`]).
pub fn first_open(ctx: &egui::Context, id: egui::Id) -> bool {
    ctx.memory(|m| m.area_rect(id.with("open")).is_none())
}

/// Draw the open field `o` over the form, as wide as the panel has room
/// for, and under it the name list, what the text comes to, and why it was
/// refused; above it where the window has no room below.
pub fn open(ui: &egui::Ui, o: Open<'_>) -> Opened {
    let ctx = ui.ctx().clone();
    let clip = ui.clip_rect().intersect(ctx.content_rect());
    let right = clip.right() - theme::SPACE_2;
    let left = o
        .slot
        .left()
        .min(right - WIDE)
        .max(clip.left() + theme::SPACE_1);
    let width = (right - left).max(o.slot.width());
    let field = egui::Rect::from_min_size(
        egui::pos2(left, o.slot.top()),
        egui::vec2(width, o.slot.height()),
    );
    let wrong = o.refused.is_some();
    let quiet = theme::egui_color(theme::text_3());
    let small = egui::FontId::monospace(theme::TEXT_SM);
    let gap = ui.spacing().icon_spacing;
    let pad = theme::SPACE_3;
    let side = |t: &str| {
        if t.is_empty() {
            0.0
        } else {
            widgets::text_width(ui, t, &small) + gap
        }
    };
    let (before, after) = (pad + side(o.mark), pad + side(o.unit));
    let response = egui::Area::new(o.id.with("open"))
        .order(egui::Order::Foreground)
        .fixed_pos(field.min)
        .show(&ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(field.size(), egui::Sense::hover());
            let frame_at = ui.painter().add(egui::Shape::Noop);
            let mid = rect.center().y;
            if !o.mark.is_empty() {
                ui.painter().text(
                    egui::pos2(rect.left() + pad, mid),
                    egui::Align2::LEFT_CENTER,
                    o.mark,
                    small.clone(),
                    theme::egui_color(theme::accent()),
                );
            }
            if !o.unit.is_empty() {
                ui.painter().text(
                    egui::pos2(rect.right() - pad, mid),
                    egui::Align2::RIGHT_CENTER,
                    o.unit,
                    small.clone(),
                    quiet,
                );
            }
            #[allow(clippy::cast_possible_truncation)]
            let margin = egui::Margin {
                left: before.min(127.0) as i8,
                right: after.min(127.0) as i8,
                top: 0,
                bottom: 0,
            };
            // The one place a formula is typed into a text edit.
            #[allow(clippy::disallowed_methods)]
            let r = ui.put(
                rect,
                egui::TextEdit::singleline(o.text)
                    .id(o.id)
                    .font(o.font.clone())
                    .text_color(theme::egui_color(theme::text_1()))
                    .frame(egui::Frame::new().inner_margin(margin))
                    .desired_width(rect.width())
                    .min_size(rect.size())
                    .vertical_align(egui::Align::Center)
                    .clip_text(true)
                    .return_key(None)
                    .event_filter(super::KEYS),
            );
            ui.painter().set(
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
            r
        })
        .inner;

    // Under it, or over it where the window has no room below: placed by
    // how tall it was drawn last.
    let under_id = o.id.with("open under");
    let tall = ctx
        .memory(|m| m.area_rect(under_id))
        .map_or(0.0, |r| r.height());
    let below = field.bottom() + 2.0 + tall <= ctx.content_rect().bottom() - theme::SPACE_2;
    let at = if below {
        field.left_bottom() + egui::vec2(0.0, 2.0)
    } else {
        field.left_top() - egui::vec2(0.0, tall + 2.0)
    };
    let cursor = cursor_of(&ctx, o.id, o.text);
    let offered = offered(o.text, cursor, o.list, o.names);
    let mut chosen = None;
    let mut make = false;
    let live = (o.live)(o.text);
    let under = egui::Area::new(under_id)
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(&ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let inner = width - 2.0 * f32::from(ui.style().spacing.menu_margin.left);
                ui.set_width(inner);
                ui.spacing_mut().item_spacing.y = theme::SPACE_1;
                if let Some((start, names)) = &offered {
                    for (k, name) in names.iter().enumerate() {
                        if list_row(ui, name, k == o.list.chosen).clicked() {
                            chosen = Some((*start, name.clone()));
                        }
                    }
                    ui.separator();
                }
                match &live {
                    Live::Comes(v) => {
                        ui.label(widgets::hint_text(format!("comes to {v}")));
                    }
                    Live::Waits(why) => {
                        ui.label(widgets::hint_text(why));
                    }
                    // Said once, as the refusal, where it is why.
                    Live::Cannot(why) if o.refused.as_ref().is_some_and(|(r, _)| r == why) => {}
                    Live::Cannot(why) => {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!("cannot be worked out: {why}"))
                                    .color(widgets::Level::Warn.color()),
                            )
                            .wrap(),
                        );
                    }
                }
                if let Some((why, unknown)) = &o.refused {
                    ui.add(egui::Label::new(widgets::error_text(why)).wrap());
                    if unknown.is_some()
                        && widgets::button(
                            ui,
                            widgets::Variant::Secondary,
                            widgets::Size::Sm,
                            Some(widgets::Icon::Plus),
                            "Make it…",
                        )
                        .clicked()
                    {
                        make = true;
                    }
                }
                ui.label(widgets::hint_text(&o.unit_line).size(theme::TEXT_SM));
            });
        })
        .response
        .rect;
    if let Some((start, name)) = chosen {
        put_in(&ctx, o.id, o.text, (start, cursor), &name, o.list);
    }
    Opened {
        response,
        rects: [field, under],
        make,
    }
}

/// A name in the list: itself in mono, what it is quiet after it, lit where
/// it is the one chosen. Clicked, it is put in; the keyboard stays in the
/// field.
fn list_row(ui: &mut egui::Ui, name: &Name, chosen: bool) -> egui::Response {
    let height = ui.spacing().interact_size.y;
    let (rect, r) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::CLICK);
    if chosen || r.hovered() {
        ui.painter().rect_filled(
            rect,
            theme::RADIUS_SM,
            theme::egui_color(theme::accent()).gamma_multiply(if chosen { 0.25 } else { 0.12 }),
        );
    }
    let written = if name.function {
        format!("{}()", name.name)
    } else {
        name.name.clone()
    };
    let font = egui::FontId::monospace(theme::TEXT_SM);
    let left = ui.painter().text(
        rect.left_center() + egui::vec2(theme::SPACE_2, 0.0),
        egui::Align2::LEFT_CENTER,
        &written,
        font,
        theme::egui_color(theme::text_1()),
    );
    let room = egui::Rect::from_x_y_ranges(
        (left.right() + theme::SPACE_3)..=(rect.right() - theme::SPACE_2),
        rect.y_range(),
    );
    ui.painter().with_clip_rect(room).text(
        room.left_center(),
        egui::Align2::LEFT_CENTER,
        &name.what,
        egui::FontId::proportional(theme::TEXT_SM),
        theme::egui_color(theme::text_3()),
    );
    r.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, chosen, &written)
    });
    r
}

/// What a field's menu offers, besides making a variable.
pub struct Menu<'a> {
    /// The field may keep a formula: a variable may be made from it, and
    /// put in it.
    pub formulas: bool,
    /// The job's variables, each with what it comes to.
    pub variables: &'a [(String, String)],
    /// What the setting is without its formula, where it has one: "12.7 mm".
    pub remove: Option<String>,
    /// The setting differs from its default.
    pub default: bool,
    /// The setting may be left out.
    pub leave_out: bool,
}

/// What was chosen from a field's menu.
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    /// Make a variable of its value, and read it.
    MakeVariable,
    /// Put this variable in it.
    Insert(String),
    /// End its formula, its value kept.
    Remove,
    /// Put it back to its default.
    Default,
    /// Leave it out.
    LeaveOut,
}

/// How a field's menu was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opening {
    /// By a right-click: at the pointer.
    Pointer,
    /// By the keyboard, or a click on its ƒ: under the field, its first item
    /// with the keyboard in it.
    Field,
}

/// The menu of the field `r` is the response of, opened as `opening` says
/// where it was asked for this frame: what was chosen from it, if anything.
pub fn menu(
    ui: &egui::Ui,
    r: &egui::Response,
    opening: Option<Opening>,
    m: &Menu<'_>,
) -> Option<Choice> {
    let id = r.id.with("menu");
    let how_id = r.id.with("menu at pointer");
    if let Some(o) = opening {
        ui.data_mut(|d| d.insert_temp(how_id, o));
    }
    let how = ui
        .data(|d| d.get_temp::<Opening>(how_id))
        .unwrap_or(Opening::Pointer);
    let mut popup = egui::Popup::menu(r)
        .id(id)
        .open_memory(opening.map(|_| egui::containers::SetOpenCommand::Bool(true)));
    if how == Opening::Pointer {
        popup = popup.at_pointer_fixed();
    }
    let first_focus = opening == Some(Opening::Field);
    let mut choice = None;
    popup.show(|ui| {
        ui.set_min_width(220.0);
        let mut first = None;
        let mut item = |ui: &mut egui::Ui, text: String, what: Choice| {
            let b = ui.button(text);
            first.get_or_insert(b.id);
            b.clicked().then(|| {
                ui.close();
                what
            })
        };
        let mut chosen = Vec::new();
        if m.formulas {
            chosen.extend(item(
                ui,
                "Make a variable from this…".into(),
                Choice::MakeVariable,
            ));
            if !m.variables.is_empty() {
                ui.menu_button("Insert variable", |ui| {
                    for (name, value) in m.variables {
                        let b = ui.button(format!("{name}   {value}"));
                        if b.clicked() {
                            chosen.push(Choice::Insert(name.clone()));
                            ui.close();
                        }
                    }
                });
            }
        }
        if let Some(keep) = &m.remove {
            chosen.extend(item(
                ui,
                format!("Remove the formula (keep {keep})"),
                Choice::Remove,
            ));
        }
        if m.default {
            chosen.extend(item(ui, "Back to the default".into(), Choice::Default));
        }
        if m.leave_out {
            chosen.extend(item(ui, "Leave it out".into(), Choice::LeaveOut));
        }
        choice = chosen.pop();
        if !m.formulas && m.remove.is_none() && !m.default && !m.leave_out {
            ui.label(widgets::hint_text("Nothing to do here"));
        }
        if first_focus && let Some(f) = first {
            ui.memory_mut(|mem| mem.request_focus(f));
        }
    });
    choice
}

/// Where a field's asking to make a variable is kept while its popup is
/// open: one at a time.
fn making_id() -> egui::Id {
    egui::Id::new("field: making a variable")
}

/// A variable being made from a field's popup.
#[derive(Debug, Clone, PartialEq)]
pub struct Making {
    /// The field it is made from.
    pub field: egui::Id,
    /// Its name, as typed.
    pub name: String,
    /// Its value, as typed, where it is asked for (Make it); where it is
    /// the field's own (Make a variable from this), what it is written as.
    pub value: String,
    /// Whether its value is asked for.
    pub ask_value: bool,
    /// What the field takes once it is made: its name, or the formula that
    /// read it before it was.
    pub formula: Option<String>,
}

/// Open the popup making a variable from the field `field`.
pub fn start_making(ctx: &egui::Context, making: Making) {
    ctx.data_mut(|d| d.insert_temp(making_id(), making));
}

/// A variable the popup made, and what its field now takes.
#[derive(Debug, Clone, PartialEq)]
pub struct Made {
    /// Its name.
    pub name: String,
    /// What it is set to.
    pub variable: Variable,
    /// What the field takes: the variable's name, or the formula that
    /// reads it.
    pub formula: String,
}

/// The popup making a variable, where field `field` opened one: its name,
/// checked as it is typed, and its value, asked for or shown. What it made,
/// once OK is pressed.
pub fn making(ui: &egui::Ui, field: egui::Id, reads: &Reads) -> Option<Made> {
    let ctx = ui.ctx().clone();
    let mut m = ctx.data(|d| d.get_temp::<Making>(making_id()))?;
    if m.field != field {
        return None;
    }
    let first_frame = ctx.data_mut(|d| {
        let seen = d
            .get_temp::<bool>(making_id().with("seen"))
            .unwrap_or(false);
        d.insert_temp(making_id().with("seen"), true);
        !seen
    });
    let name_fault = variable_name_fault(m.name.trim()).or_else(|| {
        reads
            .variable(m.name.trim())
            .map(|_| format!("there is a variable '{}' already", m.name.trim()))
    });
    let value_fault = if m.ask_value {
        value_fault(&m.value, reads)
    } else {
        None
    };
    let mut done: Option<bool> = None;
    let mut entered = false;
    let mut escaped = false;
    let modal = egui::Modal::new(making_id()).show(&ctx, |ui| {
        ui.set_width(380.0);
        let title = if m.ask_value {
            format!("Make variable {}", m.name.trim())
        } else {
            "Make a variable from this".to_string()
        };
        widgets::dialog(
            ui,
            &title,
            |ui| {
                // Enter in either field makes it, and Escape cancels it:
                // seen before the fields, which take the keys themselves.
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                escaped = ui.input(|i| i.key_pressed(egui::Key::Escape));
                ui.label("Name");
                let name_id = making_id().with("name");
                let r = ui.add(super::filter(&mut m.name).id(name_id).width(340.0));
                if first_frame && !m.ask_value {
                    r.request_focus();
                }
                let mut typing = r.has_focus();
                if let Some(why) = &name_fault {
                    ui.add(egui::Label::new(widgets::error_text(why)).wrap());
                }
                ui.add_space(theme::SPACE_2);
                if m.ask_value {
                    ui.label("Value");
                    let value_id = making_id().with("value");
                    let v = ui.add(super::filter(&mut m.value).id(value_id).width(340.0));
                    if first_frame {
                        v.request_focus();
                    }
                    typing |= v.has_focus();
                    if let Some(why) = &value_fault {
                        ui.add(egui::Label::new(widgets::error_text(why)).wrap());
                    }
                    ui.label(widgets::hint_text(reads.unit_line()).size(theme::TEXT_SM));
                } else {
                    ui.label(widgets::hint_text(format!("Its value: {}", m.value)));
                }
                // Not the Enter that chose it from the menu.
                if enter && typing && !first_frame && name_fault.is_none() && value_fault.is_none()
                {
                    entered = true;
                }
            },
            |ui| {
                let ok = name_fault.is_none() && value_fault.is_none();
                if ui
                    .add_enabled_ui(ok, |ui| {
                        widgets::button(
                            ui,
                            widgets::Variant::Primary,
                            widgets::Size::Md,
                            None,
                            "OK",
                        )
                    })
                    .inner
                    .clicked()
                {
                    done = Some(true);
                }
                if widgets::button(
                    ui,
                    widgets::Variant::Ghost,
                    widgets::Size::Md,
                    None,
                    "Cancel",
                )
                .clicked()
                {
                    done = Some(false);
                }
            },
        );
    });
    if entered {
        done = Some(true);
    }
    if escaped {
        done = Some(false);
    }
    if done.is_none() && modal.should_close() {
        done = Some(false);
    }
    match done {
        None => {
            ctx.data_mut(|d| d.insert_temp(making_id(), m));
            None
        }
        Some(made) => {
            ctx.data_mut(|d| {
                d.remove::<Making>(making_id());
                d.remove_temp::<bool>(making_id().with("seen"));
            });
            let name = m.name.trim().to_string();
            made.then(|| Made {
                variable: variable_of(&m.value),
                formula: m.formula.unwrap_or_else(|| name.clone()),
                name,
            })
        }
    }
}

/// A variable's value as typed: a plain number, or arithmetic with no unit
/// in it, its number; anything else, a length with its unit or a formula,
/// kept as the arithmetic reads it.
pub fn variable_of(text: &str) -> Variable {
    let written = as_written(text);
    let with_unit = Expr::parse(&written).is_ok_and(|e| e.has_lengths());
    match read(text, 1.0) {
        Read::Shown(v) if !with_unit => Variable::Number(v),
        _ => Variable::Formula(written.trim().to_string()),
    }
}

/// Why `text` cannot be a new variable's value, reading `reads`' variables:
/// empty, unreadable, reading a name no variable has or an operation's.
pub fn value_fault(text: &str, reads: &Reads) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return Some("a value is wanted".into());
    }
    match read(text, 1.0) {
        Read::Shown(_) | Read::Length(_) => None,
        Read::Unit(..) => Some("a variable is a number or a length: no other unit".into()),
        Read::Formula(f) => {
            let expr = Expr::parse(&f).ok()?;
            for (name, _) in expr.names() {
                if reads.variable(name).is_some() || name == "tolerance" {
                    continue;
                }
                return Some(if EXPRESSION_NAMES.iter().any(|(n, _)| *n == name) {
                    format!("'{name}' is an operation's: a variable cannot read it")
                } else {
                    no_such(&[name.to_string()])
                });
            }
            None
        }
        Read::Refused(why) => Some(
            Expr::parse(text)
                .err()
                .map_or_else(|| why.to_string(), |e| e.to_string()),
        ),
    }
}

/// A name for a variable made from the setting at `setting`, that no
/// variable has and any formula may read: the setting's own name, with a
/// number after it where that is taken.
pub fn name_for(setting: &str, reads: &Reads) -> String {
    let last = setting
        .split(',')
        .next()
        .unwrap_or(setting)
        .rsplit('.')
        .find(|k| k.parse::<usize>().is_err())
        .unwrap_or("value");
    let free = |n: &str| variable_name_fault(n).is_none() && reads.variable(n).is_none();
    if free(last) {
        return last.to_string();
    }
    (1..)
        .map(|k| format!("{last}_{k}"))
        .find(|n| free(n))
        .unwrap_or_else(|| "value".into())
}

/// Where variables made from fields' popups wait for the panel, which has
/// the job, to make them.
fn made_id() -> egui::Id {
    egui::Id::new("field: variables made")
}

/// A variable made from a field's popup, for the panel to put in the job.
pub fn hand_made(ctx: &egui::Context, name: String, variable: Variable) {
    ctx.data_mut(|d| {
        let mut all: Vec<(String, Variable)> = d.get_temp(made_id()).unwrap_or_default();
        all.push((name, variable));
        d.insert_temp(made_id(), all);
    });
}

/// The variables made from fields' popups since last asked.
pub fn take_made(ctx: &egui::Context) -> Vec<(String, Variable)> {
    ctx.data_mut(|d| d.remove_temp::<Vec<(String, Variable)>>(made_id()))
        .unwrap_or_default()
}

/// A form for the tests whose every setting keeps a length's formula, a
/// formula coming to the number it starts with, with `given` the formulas
/// it keeps and `faults` why any cannot be worked out; reading the
/// variables `variables`, each with what it comes to.
#[cfg(any(test, feature = "testing"))]
pub fn for_tests(
    given: &[(&str, &str)],
    faults: &[(&str, &str)],
    variables: &[(&str, &str)],
) -> Given {
    struct Any;
    impl Owner for Any {
        fn keeps(&self, _: &str) -> Option<Quantity> {
            Some(Quantity::Length)
        }
        fn tries(&self, _: &str, text: &str) -> Result<Option<f64>, String> {
            let lead: String = text
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            Ok(Some(lead.parse().unwrap_or(1.0)))
        }
        fn reads(&self, _: &str) -> Option<Amount> {
            None
        }
    }
    let pairs = |p: &[(&str, &str)]| -> Vec<(String, String)> {
        p.iter()
            .map(|(a, b)| ((*a).to_string(), (*b).to_string()))
            .collect()
    };
    Given::new(
        Rc::new(Any),
        Rc::new(Reads {
            variables: pairs(variables),
            names: Vec::new(),
            unit: LengthUnit::Mm,
        }),
        (
            pairs(given).into_iter().collect(),
            pairs(faults).into_iter().collect(),
        ),
        "",
        Rc::new(|_: &str| false),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn reads() -> Reads {
        Reads {
            variables: vec![
                ("stock_height".into(), "38.1 mm".into()),
                ("stock_width".into(), "120 mm".into()),
            ],
            names: vec![("tolerance".into(), "the job's tolerance".into())],
            unit: LengthUnit::Mm,
        }
    }

    /// The word typed before the cursor is a name begun; a number's unit is
    /// not one.
    #[test]
    fn the_word_typed_is_a_name_not_a_unit() {
        assert_eq!(word_at("stock_h", 7), Some((0, "stock_h".into())));
        assert_eq!(word_at("2 * sto", 7), Some((4, "sto".into())));
        assert_eq!(word_at("2in", 3), None);
        assert_eq!(word_at("2 in", 4), None);
        assert_eq!(word_at("12", 2), None);
        assert_eq!(word_at("min(2", 3), Some((0, "min".into())));
        assert!(reads_a_name("stock_height / 2"));
        assert!(!reads_a_name("2in + 3 mm"));
        assert!(!reads_a_name("40 in/min"));
        assert!(reads_a_name("min(2; 3)"));
    }

    /// The list offers the variables first, narrowed as letters are typed,
    /// and closes once a name is typed whole or put in.
    #[test]
    fn the_list_narrows_and_closes() {
        let all = names(&reads());
        let list = List::default();
        let (_, offered_names) = offered("st", 2, &list, &all).unwrap();
        assert_eq!(offered_names[0].name, "stock_height");
        assert_eq!(offered_names[1].name, "stock_width");
        let (_, narrowed) = offered("stock_w", 7, &list, &all).unwrap();
        assert_eq!(narrowed.len(), 1);
        assert!(
            offered("stock_width", 11, &list, &all).is_none(),
            "typed whole"
        );
        // One name typed whole that others begin with is not made one of them.
        let more = names(&Reads {
            variables: vec![("stepover_1".into(), "2 mm".into())],
            names: vec![("stepover".into(), "the stepover".into())],
            unit: LengthUnit::Mm,
        });
        assert!(offered("stepove", 7, &list, &more).is_some());
        assert!(offered("stepover", 8, &list, &more).is_none());
        let (_, functions) = offered("ro", 2, &list, &all).unwrap();
        assert!(functions.iter().any(|n| n.name == "round" && n.function));
        let closed = List {
            chosen: 0,
            closed_for: Some("st".into()),
        };
        assert!(offered("st", 2, &closed, &all).is_none());
        assert!(offered("sto", 3, &closed, &all).is_some(), "open again");
    }

    /// A name no variable has is said; one an operation reads is left to
    /// the formula's own reason.
    #[test]
    fn a_name_no_variable_has_is_said() {
        let r = reads();
        assert_eq!(unknown("stock_hieght * 2", &r), ["stock_hieght"]);
        assert!(unknown("stock_height + tolerance", &r).is_empty());
        assert!(unknown("tool_diameter", &r).is_empty());
        assert_eq!(
            no_such(&unknown("stock_hieght", &r)),
            "there is no variable 'stock_hieght'"
        );
    }

    /// A variable made from a setting is named for it, and never as one
    /// taken or one a formula would read as something else.
    #[test]
    fn a_variable_is_named_for_its_setting() {
        let r = reads();
        assert_eq!(name_for("heights.top.offset", &r), "offset");
        assert_eq!(name_for("passes.stepover", &r), "stepover_1");
        assert_eq!(name_for("size.0", &r), "size");
        assert_eq!(variable_of("2*3"), Variable::Number(6.0));
        assert_eq!(variable_of("38mm"), Variable::Formula("38mm".into()));
        assert_eq!(variable_of("2,5mm"), Variable::Formula("2.5mm".into()));
        assert_eq!(
            variable_of("2in / 1in"),
            Variable::Formula("2in / 1in".into())
        );
        assert!(value_fault("stock_height / 2", &r).is_none());
        assert!(value_fault("tool_diameter", &r).is_some());
        assert!(value_fault("", &r).is_some());
    }
}
