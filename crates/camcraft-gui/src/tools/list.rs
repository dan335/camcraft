//! A list of tools, wherever one is shown: in the tool library, in the picker
//! and in a machine's tool table. What narrows it (words, types, a size), what
//! orders it (any column, either way), the keys that go through it, and how a
//! tool reads in it: its shape drawn small, its name, and its description
//! under that, as many tools are named by a maker's code that says nothing.

use std::cmp::Ordering;
use std::collections::HashMap;

use camcraft_job::{ToolKind, ToolSpec};
use camcraft_session::library::FolderPath;
pub use camcraft_session::library::search::Size;
use camcraft_session::library::search::tool_matches;
use eframe::egui;

use crate::tools::drawing::{kind_name, paint_shape};
use crate::tools::table::dim;
use camcraft_ui::field::{self, choice};
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Icon, Variant};

/// The height of a tool's row: two lines of text.
pub const ROW: f32 = 42.0;

/// How wide a tool's small picture is, in its row.
const SHAPE: f32 = 26.0;

/// A tool in a list.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed<'a> {
    /// Its folder in the library, from the top; none for a job's.
    pub folder: FolderPath,
    /// Its name.
    pub name: &'a str,
    /// Itself.
    pub tool: &'a ToolSpec,
    /// Its number on a machine, where it has one.
    pub number: Option<u32>,
}

/// What a list is narrowed to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filters {
    /// The words typed ([`tool_matches`]).
    pub words: String,
    /// The types shown; none for every type.
    kinds: Vec<ToolKind>,
    /// The size shown; none for every size.
    size: Option<Size>,
}

impl Filters {
    /// Whether nothing is narrowed.
    pub fn is_empty(&self) -> bool {
        self.words.trim().is_empty() && self.kinds.is_empty() && self.size.is_none()
    }

    /// Show every tool again.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Whether `t` is shown.
    pub fn wants(&self, t: &Listed<'_>) -> bool {
        self.wants_kind(t) && self.wants_size(t) && self.wants_words(t)
    }

    fn wants_kind(&self, t: &Listed<'_>) -> bool {
        self.kinds.is_empty() || self.kinds.contains(&t.tool.kind)
    }

    fn wants_size(&self, t: &Listed<'_>) -> bool {
        self.size.is_none_or(|s| s == Size::of(t.tool.diameter))
    }

    fn wants_words(&self, t: &Listed<'_>) -> bool {
        tool_matches(&t.folder, t.name, t.tool, &self.words)
    }

    /// The field the words are typed in, `width` wide and named `id`, with the
    /// button that empties it.
    pub fn search(&mut self, ui: &mut egui::Ui, id: egui::Id, width: f32) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_2;
            let icon = Icon::Search.text(16.0);
            ui.label(icon.color(theme::egui_color(theme::text_3())));
            let clear = theme::CONTROL_MD + theme::SPACE_2;
            ui.add(
                field::filter(&mut self.words)
                    .id(id)
                    .hint("Search, such as 1/4 upcut")
                    .width(width - 16.0 - theme::SPACE_2 - clear),
            )
            .on_hover_text(
                "Finds tools by name, description, maker, type, size, folder or preset. \
                 Type several words to narrow it down.",
            );
            if !self.words.is_empty()
                && widgets::icon_button(ui, Icon::X, "clear the search").clicked()
            {
                self.words.clear();
            }
        });
    }

    /// The types and the sizes there are among `all`, to narrow the list to.
    /// Each says how many the rest of what is asked leaves of it. Nothing to
    /// choose between, no choice is shown.
    pub fn choices(&mut self, ui: &mut egui::Ui, id: &str, all: &[Listed<'_>]) {
        let mut kinds: Vec<(ToolKind, usize)> = Vec::new();
        let mut sizes: Vec<(Size, f64, usize)> = Vec::new();
        for t in all {
            let words = self.wants_words(t);
            let kind = usize::from(words && self.wants_size(t));
            match kinds.iter_mut().find(|(k, _)| *k == t.tool.kind) {
                Some((_, n)) => *n += kind,
                None => kinds.push((t.tool.kind, kind)),
            }
            let size = usize::from(words && self.wants_kind(t));
            let of = Size::of(t.tool.diameter);
            match sizes.iter_mut().find(|(s, _, _)| *s == of) {
                Some((_, _, n)) => *n += size,
                None => sizes.push((of, t.tool.diameter, size)),
            }
        }
        // What is chosen stays to be let go of, though no tool here is of it.
        for k in &self.kinds {
            if !kinds.iter().any(|(there, _)| there == k) {
                kinds.push((*k, 0));
            }
        }
        kinds.sort_by_key(|(k, _)| place(*k));
        sizes.sort_by(|a, b| a.1.total_cmp(&b.1));
        if kinds.len() < 2 && sizes.len() < 2 && self.size.is_none() && self.kinds.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_2, theme::SPACE_2);
            if sizes.len() > 1 || self.size.is_some() {
                let shown = self
                    .size
                    .map_or_else(|| "Any size".to_string(), |s| s.to_string());
                choice::Select::new((id, "size"), shown)
                    .width(108.0)
                    .show(ui, |list| {
                        if list.option(self.size.is_none(), "Any size") {
                            self.size = None;
                        }
                        for (size, _, n) in &sizes {
                            // One the rest of what is asked leaves none of.
                            if *n == 0 && self.size != Some(*size) {
                                continue;
                            }
                            if list.option(self.size == Some(*size), format!("{size}  ({n})")) {
                                self.size = Some(*size);
                            }
                        }
                    });
            }
            if kinds.len() > 1 || !self.kinds.is_empty() {
                for (kind, n) in kinds {
                    let on = self.kinds.contains(&kind);
                    let tools = if n == 1 { "tool" } else { "tools" };
                    let chip = choice::chip(ui, on, on || n > 0, kind_name(kind));
                    if chip.on_hover_text(format!("{n} {tools}")).clicked() {
                        if on {
                            self.kinds.retain(|k| *k != kind);
                        } else {
                            self.kinds.push(kind);
                        }
                    }
                }
            }
        });
    }

    /// How many of `all` tools are `shown`, and, where that is not all of
    /// them, the way back to all.
    pub fn tally(&mut self, ui: &mut egui::Ui, shown: usize, all: usize) {
        let tools = if all == 1 { "tool" } else { "tools" };
        if self.is_empty() {
            ui.label(widgets::hint_text(format!("{all} {tools}")));
            return;
        }
        ui.label(widgets::hint_text(format!("{shown} of {all} {tools}")));
        if widgets::button(ui, Variant::Ghost, widgets::Size::Sm, None, "Clear filters").clicked() {
            self.clear();
        }
    }
}

/// Where a type comes among the types.
fn place(kind: ToolKind) -> usize {
    ToolKind::TYPE_NAMES
        .iter()
        .position(|(k, _)| *k == kind)
        .unwrap_or(usize::MAX)
}

/// A column a list is ordered by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    /// The number on a machine.
    Number,
    /// The name.
    Name,
    /// The type, and by size within it.
    Type,
    /// The diameter.
    Size,
    /// The number of flutes.
    Flutes,
    /// The folder.
    Folder,
}

/// How a list is ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order {
    /// By which column.
    pub by: Column,
    /// Largest or last first.
    pub down: bool,
}

impl Order {
    /// By `by`, smallest or first first.
    pub fn by(by: Column) -> Self {
        Self { by, down: false }
    }

    /// Column `by`'s header clicked: by it, or the other way round where it
    /// is by it already.
    pub fn click(&mut self, by: Column) {
        *self = Self {
            by,
            down: self.by == by && !self.down,
        };
    }

    /// Put `rows` in order. A tool with nothing in the column is last either
    /// way round, and tools alike in it are by type, by size, by name, then by
    /// folder.
    pub fn sort(self, rows: &mut [Listed<'_>]) {
        // Compared in place: a key would copy a folder path per comparison,
        // every frame.
        rows.sort_by(|a, b| {
            let size = |t: &Listed<'_>, u: &Listed<'_>| t.tool.diameter.total_cmp(&u.tool.diameter);
            let kind = |t: &Listed<'_>, u: &Listed<'_>| place(t.tool.kind).cmp(&place(u.tool.kind));
            let way = |o: Ordering| if self.down { o.reverse() } else { o };
            let first = match self.by {
                Column::Number => known(a.number, b.number, way),
                Column::Flutes => known(a.tool.flutes, b.tool.flutes, way),
                Column::Name => way(natural(a.name, b.name)),
                Column::Type => way(kind(a, b)),
                Column::Size => way(size(a, b)),
                Column::Folder => way(a.folder.cmp(&b.folder)),
            };
            first
                .then_with(|| kind(a, b))
                .then_with(|| size(a, b))
                .then_with(|| natural(a.name, b.name))
                .then_with(|| a.folder.cmp(&b.folder))
        });
    }
}

/// `a` and `b` in order, `way` round, one there is none of last.
fn known(a: Option<u32>, b: Option<u32>, way: impl Fn(Ordering) -> Ordering) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => way(a.cmp(&b)),
        (a, b) => a.is_none().cmp(&b.is_none()),
    }
}

/// `a` and `b` as a person puts names in order: ignoring case, and a number in
/// one by what it comes to, so `tool-9` is before `tool-10`.
fn natural(a: &str, b: &str) -> Ordering {
    /// The digits `text` starts with, less the noughts before them, and what
    /// follows.
    fn number(text: &str) -> Option<(&str, &str)> {
        let end = text
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(text.len());
        let (digits, rest) = text.split_at(end);
        (end > 0).then(|| (digits.trim_start_matches('0'), rest))
    }
    let (mut x, mut y) = (a, b);
    loop {
        if let (Some((m, after_m)), Some((n, after_n))) = (number(x), number(y)) {
            let by = m.len().cmp(&n.len()).then_with(|| m.cmp(n));
            if by != Ordering::Equal {
                return by;
            }
            (x, y) = (after_m, after_n);
            continue;
        }
        let (mut p, mut q) = (x.chars(), y.chars());
        match (p.next(), q.next()) {
            (Some(c), Some(d)) => {
                let by = c.to_lowercase().cmp(d.to_lowercase());
                if by != Ordering::Equal {
                    return by;
                }
                (x, y) = (p.as_str(), q.as_str());
            }
            // One is the start of the other, or they differ in case alone.
            (c, d) => return c.is_some().cmp(&d.is_some()).then_with(|| a.cmp(b)),
        }
    }
}

/// How many of `tools` are in each folder, the folders inside it included.
pub fn counts(tools: &[Listed<'_>]) -> HashMap<FolderPath, usize> {
    let mut out = HashMap::new();
    for t in tools {
        for deep in 0..=t.folder.len() {
            let at = t.folder.get(..deep).unwrap_or_default();
            // Looked for first, so that a folder's path is copied once.
            if let Some(n) = out.get_mut(at) {
                *n += 1;
            } else {
                out.insert(at.to_vec(), 1);
            }
        }
    }
    out
}

/// What the keys pressed ask of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// The row above the one selected.
    Up,
    /// The row below it.
    Down,
    /// Use the one selected.
    Use,
}

/// What the keyboard asks of the list searched with field `search`: Up and
/// Down go through it while the search is typed, and Enter takes the tool.
/// Asked before the field is drawn, which would take Enter for itself. With
/// `alone`, where nothing else on the screen answers keys, it is asked with
/// the keyboard nowhere too.
pub fn keys(ctx: &egui::Context, search: egui::Id, alone: bool) -> Option<Key> {
    let on = ctx.memory(|m| m.focused());
    if on.map_or(!alone, |id| id != search) {
        return None;
    }
    ctx.input_mut(|i| {
        [
            (egui::Key::ArrowUp, Key::Up),
            (egui::Key::ArrowDown, Key::Down),
            (egui::Key::Enter, Key::Use),
        ]
        .into_iter()
        .find_map(|(k, asks)| i.consume_key(egui::Modifiers::NONE, k).then_some(asks))
    })
}

/// The row to select of `len`, `key` pressed with row `at` selected: the first
/// where none is. None where that moves nothing.
pub fn step(key: Key, at: Option<usize>, len: usize) -> Option<usize> {
    let to = match (key, at) {
        (Key::Use, _) => return None,
        (_, None) => 0,
        (Key::Up, Some(i)) => i.checked_sub(1)?,
        (Key::Down, Some(i)) => i + 1,
    };
    (to < len).then_some(to)
}

/// A tool's folder, `below` the one showing, as a cell has room for: the last
/// of its names, and the whole path under the pointer.
pub fn folder_cell(ui: &mut egui::Ui, below: &[String]) {
    ui.add_space(theme::SPACE_3);
    if let Some(name) = below.last() {
        ui.add(
            dim(name.clone())
                .selectable(false)
                .sense(egui::Sense::hover()),
        )
        .on_hover_text(below.join(" / "));
    }
}

/// A tool as a list shows it: its shape, its name, brightest when `selected`,
/// and its description under that. Quiet where it is `faint`.
pub fn tool_cell(ui: &mut egui::Ui, name: &str, tool: &ToolSpec, selected: bool, faint: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(SHAPE, ROW - 8.0), egui::Sense::hover());
    paint_shape(ui.painter(), rect, tool, faint);
    ui.add_space(theme::SPACE_2);
    let color = match (faint, selected) {
        (true, _) => theme::text_4(),
        (_, true) => theme::text_1(),
        _ => theme::text_2(),
    };
    let name = egui::RichText::new(name).color(theme::egui_color(color));
    let line = |text: egui::RichText| egui::Label::new(text).truncate().selectable(false);
    let comment = tool.comment.trim();
    if comment.is_empty() {
        ui.add(line(name));
        return;
    }
    // Two lines, their middle on the row's.
    let height = ui.text_style_height(&egui::TextStyle::Body) + theme::TEXT_SM + 6.0;
    let size = egui::vec2(ui.available_width(), height);
    let top = egui::Layout::top_down(egui::Align::Min);
    ui.allocate_ui_with_layout(size, top, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add(line(name));
        let color = if faint {
            theme::text_4()
        } else {
            theme::text_3()
        };
        let comment = egui::RichText::new(comment).size(theme::TEXT_SM);
        ui.add(line(comment.color(theme::egui_color(color))));
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn tool(kind: ToolKind, diameter: f64, flutes: Option<u32>) -> ToolSpec {
        ToolSpec {
            kind,
            diameter,
            flutes,
            ..ToolSpec::default()
        }
    }

    fn listed<'a>(name: &'a str, tool: &'a ToolSpec, number: Option<u32>) -> Listed<'a> {
        Listed {
            folder: Vec::new(),
            name,
            tool,
            number,
        }
    }

    fn names(rows: &[Listed<'_>]) -> Vec<String> {
        rows.iter().map(|r| r.name.to_string()).collect()
    }

    /// A header clicked orders by its column, and clicked again the other way
    /// round; a tool with nothing in the column is last both ways.
    #[test]
    fn a_list_is_ordered_by_any_column_either_way() {
        let (a, b, c) = (
            tool(ToolKind::Ball, 6.0, Some(2)),
            tool(ToolKind::Flat, 12.0, None),
            tool(ToolKind::Flat, 3.0, Some(4)),
        );
        let mut rows = [
            listed("tool-10", &a, Some(7)),
            listed("Tool-9", &b, None),
            listed("tool-1", &c, Some(2)),
        ];
        let mut order = Order::by(Column::Name);
        let mut sorted = |order: Order| {
            order.sort(&mut rows);
            names(&rows)
        };
        assert_eq!(sorted(order), ["tool-1", "Tool-9", "tool-10"]);
        order.click(Column::Name);
        assert_eq!(sorted(order), ["tool-10", "Tool-9", "tool-1"]);
        order.click(Column::Size);
        assert_eq!(sorted(order), ["tool-1", "tool-10", "Tool-9"]);
        order.click(Column::Type);
        assert_eq!(sorted(order), ["tool-1", "Tool-9", "tool-10"]);
        for by in [Column::Number, Column::Flutes] {
            order.click(by);
            let up = sorted(order);
            order.click(by);
            let down = sorted(order);
            assert_eq!((up[2].as_str(), down[2].as_str()), ("Tool-9", "Tool-9"));
            assert_eq!((&up[0], &up[1]), (&down[1], &down[0]));
        }
    }

    /// Types and a size narrow a list with the words, all at once.
    #[test]
    fn a_list_is_narrowed_by_type_size_and_words() {
        let (a, b) = (
            tool(ToolKind::Ball, 6.35, None),
            tool(ToolKind::Flat, 6.35, None),
        );
        let (a, b) = (listed("round", &a, None), listed("square", &b, None));
        let mut f = Filters::default();
        assert!(f.is_empty() && f.wants(&a) && f.wants(&b));
        f.kinds.push(ToolKind::Ball);
        assert!(f.wants(&a) && !f.wants(&b));
        f.size = Some(Size::of(6.35));
        f.words = "round".into();
        assert!(f.wants(&a));
        f.size = Some(Size::of(6.0));
        assert!(!f.wants(&a) && !f.is_empty());
        f.clear();
        assert!(f.wants(&b));
    }

    /// The keys go from row to row and stop at the ends.
    #[test]
    fn the_keys_stop_at_the_ends() {
        assert_eq!(step(Key::Down, None, 3), Some(0));
        assert_eq!(step(Key::Down, Some(0), 3), Some(1));
        assert_eq!(step(Key::Down, Some(2), 3), None);
        assert_eq!(step(Key::Up, Some(0), 3), None);
        assert_eq!(step(Key::Down, None, 0), None);
    }

    /// A folder counts the tools of the folders inside it.
    #[test]
    fn a_folder_counts_those_inside_it() {
        let t = ToolSpec::default();
        let mut deep = listed("a", &t, None);
        deep.folder = vec!["x".into(), "y".into()];
        let n = counts(&[deep, listed("b", &t, None)]);
        assert_eq!(n[&Vec::new()], 2);
        assert_eq!(n[&vec!["x".to_string()]], 1);
        assert_eq!(n[&vec!["x".to_string(), "y".to_string()]], 1);
    }
}
