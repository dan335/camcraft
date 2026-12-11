//! How the tree draws a row ([decision 0095]).
//!
//! The Job is the tree's title. Variables, Models, Layouts, Setups and NC
//! programs are sections: quiet spaced capitals with a hairline and room
//! above, as the panels' own sections are. Each thing in them is a row:
//! its twisty where it holds anything, its picture ([`Kind`]), its name, then
//! at the right end of the tree, in columns, its second-rank words (a time, a
//! machine, *untested*), its status and its +. A layout's Stocks and Models
//! are small quiet lines, lighter than a section and plainly not things.
//!
//! The name wins: in a narrow tree the second-rank words give way, the
//! leftmost first, before the name is shortened; what gave way is said on
//! hovering the row. A section's + always shows, as does an empty group's,
//! adding being all there is to do there; a row's shows while it is hovered,
//! selected or has the keyboard, and Tab reaches it at rest all the same.
//!
//! [decision 0095]: ../../../../docs/decisions/0095-how-the-tree-is-drawn.md

use camcraft_core::job::StrategySpec;
use eframe::egui;

use crate::progress::ROW_BAR;
use crate::ui::theme::{self, Tint};
use crate::ui::widgets::{self, Icon};

/// The height of a thing's row, of a layout's group's, of a section's
/// heading and of the title, in points.
const ITEM: f32 = 26.0;
const GROUP: f32 = 22.0;
const HEADING: f32 = 26.0;
const TITLE: f32 = 32.0;
/// The room above a section's heading, its hairline in the middle of it.
const SECTION_GAP: f32 = 12.0;
/// How far each depth is indented, and the room at either end of a row.
const INDENT: f32 = 14.0;
const PAD: f32 = 6.0;
/// The twisty's room, and the picture's, which is the picture and a gap.
const TWISTY: f32 = 14.0;
const PICTURE: f32 = 20.0;
/// The size the pictures are drawn at, and a group's twisty.
const ICON_SIZE: f32 = 14.0;
const TWISTY_SIZE: f32 = 12.0;
/// The status's column, and the +'s, at the right end.
const STATUS: f32 = 14.0;
const PLUS: f32 = 22.0;
/// The gap between the pieces of the second rank, and before them.
const GAP: f32 = 8.0;

/// What kind of thing a row is, which its picture says: one picture for each,
/// an operation's saying its family. A model is one picture wherever it
/// stands, in the job's Models or laid in a layout: it is the same model
/// ([decision 0094]'s one word for one thing).
///
/// [decision 0094]: ../../../../docs/decisions/0094-tree-groups-and-drag-and-drop.md
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Variable,
    Model,
    Stock,
    Layout,
    Setup,
    /// An operation that takes the bulk of the material away, in levels.
    Clearing,
    /// One that follows the surface: the 3D finishes.
    Finishing,
    /// One that follows an outline in 2D.
    Outline,
    /// One that makes a hole.
    Holes,
    NcProgram,
    /// A fixture of a setup, holding the work down.
    Fixture,
}

impl Kind {
    /// Every kind.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub const ALL: [Kind; 11] = [
        Kind::Variable,
        Kind::Model,
        Kind::Stock,
        Kind::Layout,
        Kind::Setup,
        Kind::Clearing,
        Kind::Finishing,
        Kind::Outline,
        Kind::Holes,
        Kind::NcProgram,
        Kind::Fixture,
    ];

    /// Its picture.
    pub fn icon(self) -> Icon {
        match self {
            Kind::Variable => Icon::Variable,
            Kind::Model => Icon::Model,
            Kind::Stock => Icon::Stock,
            Kind::Layout => Icon::Layout,
            Kind::Setup => Icon::Setup,
            Kind::Clearing => Icon::Clearing,
            Kind::Finishing => Icon::Finishing,
            Kind::Outline => Icon::Outline,
            Kind::Holes => Icon::Holes,
            Kind::NcProgram => Icon::NcProgram,
            Kind::Fixture => Icon::Fixture,
        }
    }

    /// The family of an operation of `strategy`.
    pub fn of(strategy: &StrategySpec) -> Kind {
        match strategy {
            StrategySpec::Adaptive { .. }
            | StrategySpec::PocketClearing { .. }
            | StrategySpec::Adaptive2d { .. }
            | StrategySpec::Pocket { .. }
            | StrategySpec::Face { .. } => Kind::Clearing,
            StrategySpec::Parallel { .. }
            | StrategySpec::Scallop { .. }
            | StrategySpec::Spiral3d { .. }
            | StrategySpec::GrainFinish { .. }
            | StrategySpec::Contour { .. }
            | StrategySpec::Ramp { .. }
            | StrategySpec::Pencil { .. }
            | StrategySpec::Project { .. }
            | StrategySpec::Morph { .. }
            | StrategySpec::Flat { .. }
            | StrategySpec::Spiral { .. }
            | StrategySpec::Radial { .. }
            | StrategySpec::MorphedSpiral { .. } => Kind::Finishing,
            StrategySpec::Profile { .. }
            | StrategySpec::Slot { .. }
            | StrategySpec::Trace { .. }
            | StrategySpec::Engrave { .. }
            | StrategySpec::Chamfer2d { .. } => Kind::Outline,
            StrategySpec::Drill { .. }
            | StrategySpec::Bore { .. }
            | StrategySpec::Circular { .. }
            | StrategySpec::Thread { .. } => Kind::Holes,
        }
    }
}

/// What a row is, which says how it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    /// The job: the tree's title.
    Title,
    /// Variables, Models, Layouts, Setups, NC programs: quiet capitals, its +
    /// always shown.
    Section,
    /// A layout's Stocks or Models: a small quiet line.
    Group,
    /// A thing: its picture and its name.
    Item,
    /// A quiet line that says something, chosen by nothing.
    Note,
}

impl Style {
    fn height(self) -> f32 {
        match self {
            Style::Title => TITLE,
            Style::Section => HEADING,
            Style::Item => ITEM,
            Style::Group | Style::Note => GROUP,
        }
    }
}

/// How a row's name is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    Plain,
    /// The setup the view shows: its name in SemiBold, its picture in the
    /// text's colour.
    Shown,
    /// A formula of its cannot be worked out, or its model failed to load.
    Fault,
    /// Turned off: quiet and struck through.
    Off,
}

/// A word of a row's second rank, right-aligned at the end of the tree.
pub(super) enum Rank {
    /// Words, quiet: a machine, a sheet, what it waits for.
    Words(String),
    /// A figure, in the figures' type: a time, a work offset, a value.
    Figure(String),
    /// A state in a small outlined pill: *untested*.
    Pill(String),
    /// A fault in a word, on the warning's tint: *no tool*.
    Warn(String),
    /// The layout a setup cuts: its picture and its name.
    Layout(String),
    /// The thin bar of a run in flight, as far as it has got, and its
    /// percent or what it is doing.
    Bar(Option<f64>, String),
}

impl Rank {
    /// Its words, for the hover of a row it gave way on and for its
    /// description to a screen reader.
    fn words(&self) -> &str {
        match self {
            Rank::Words(t)
            | Rank::Figure(t)
            | Rank::Pill(t)
            | Rank::Warn(t)
            | Rank::Layout(t)
            | Rank::Bar(_, t) => t,
        }
    }
}

/// A piece of the second rank, and what it says on hovering.
pub(super) struct Piece {
    pub rank: Rank,
    pub hover: Option<String>,
}

impl Piece {
    pub fn new(rank: Rank) -> Self {
        Self { rank, hover: None }
    }

    pub fn hover(mut self, text: impl Into<String>) -> Self {
        self.hover = Some(text.into());
        self
    }
}

/// What a row's + adds.
pub(super) enum Adds<'a> {
    /// One thing, named: the + adds it at once, and says so on hovering it.
    One(&'a str, Box<dyn FnOnce() + 'a>),
    /// Several, in the menu the + opens: what they are, on hovering it, and
    /// the menu's items, the same as the row's right-click menu offers.
    Menu(&'a str, Box<dyn FnOnce(&mut egui::Ui) + 'a>),
}

impl Adds<'_> {
    fn about(&self) -> &str {
        match self {
            Adds::One(about, _) | Adds::Menu(about, _) => about,
        }
    }
}

/// What draws a row's status: whether it was clicked.
pub(super) type DrawStatus<'a> = Box<dyn FnOnce(&mut egui::Ui) -> bool + 'a>;

/// A row to draw.
pub(super) struct Row<'a> {
    pub style: Style,
    /// How deep it is: 0 for a section's own rows.
    pub depth: u8,
    /// Its id, kept across frames: the row's, its twisty's and its +'s
    /// grow from it.
    pub id: egui::Id,
    pub kind: Option<Kind>,
    /// Its name, which is its label to a screen reader and to the tests.
    pub name: String,
    /// The place of an operation, drawn quiet before its name: its label is
    /// `n. name`.
    pub number: Option<usize>,
    pub look: Look,
    /// What its name says on hovering.
    pub hover: Option<String>,
    pub selected: bool,
    /// How many a section or a group holds, drawn beside its name; a group
    /// holding none says so.
    pub count: Option<usize>,
    /// Its second rank, drawn left to right; in a narrow tree they give way
    /// from the left.
    pub rank: Vec<Piece>,
    /// Its status, drawn in the status's column: whether it was clicked.
    pub status: Option<DrawStatus<'a>>,
    pub adds: Option<Adds<'a>>,
    /// Where it holds rows of its own: open or folded, kept under its id.
    pub branch: bool,
    /// The operation the playhead is in: its mark, in the twisty's room.
    pub playhead: bool,
    /// A heading that only folds: a click anywhere on it folds or opens it,
    /// as its chevron does; it is never selected or lit as a selectable row
    /// is. Holding nothing, it takes no click but its menu's.
    pub folds: bool,
    /// The + key was pressed for the row it belongs to, which has no + of
    /// its own: its + answers as if pressed for it ([`plus_pressed`]).
    pub keyed: bool,
}

impl<'a> Row<'a> {
    /// A row of `style` named `name`, `id` kept across frames.
    pub fn new(style: Style, id: egui::Id, name: impl Into<String>) -> Self {
        Self {
            style,
            depth: 0,
            id,
            kind: None,
            name: name.into(),
            number: None,
            look: Look::Plain,
            hover: None,
            selected: false,
            count: None,
            rank: Vec::new(),
            status: None,
            adds: None,
            branch: false,
            playhead: false,
            folds: false,
            keyed: false,
        }
    }

    /// A heading that only folds ([`Row::folds`]).
    pub fn folds(mut self) -> Self {
        self.folds = true;
        self
    }

    pub fn depth(mut self, depth: u8) -> Self {
        self.depth = depth;
        self
    }

    pub fn kind(mut self, kind: Kind) -> Self {
        self.kind = Some(kind);
        self
    }

    pub fn number(mut self, number: usize) -> Self {
        self.number = Some(number);
        self
    }

    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }

    pub fn hover(mut self, text: impl Into<String>) -> Self {
        self.hover = Some(text.into());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    pub fn rank(mut self, piece: Piece) -> Self {
        self.rank.push(piece);
        self
    }

    pub fn status(mut self, status: impl FnOnce(&mut egui::Ui) -> bool + 'a) -> Self {
        self.status = Some(Box::new(status));
        self
    }

    pub fn adds(mut self, adds: Adds<'a>) -> Self {
        self.adds = Some(adds);
        self
    }

    pub fn branch(mut self) -> Self {
        self.branch = true;
        self
    }

    pub fn playhead(mut self, here: bool) -> Self {
        self.playhead = here;
        self
    }

    /// The + key pressed for another row, whose + this one's is
    /// ([`Row::keyed`]).
    pub fn keyed(mut self, keyed: bool) -> Self {
        self.keyed = keyed;
        self
    }

    /// Its label: its name, an operation's with its place before it.
    fn label(&self) -> String {
        match self.number {
            Some(n) => format!("{n}. {}", self.name),
            None => self.name.clone(),
        }
    }
}

/// A row drawn.
pub(super) struct Drawn {
    /// The row's own response: clicked to select, right-clicked for its
    /// menu, dragged to carry it.
    pub row: egui::Response,
    /// Where it is, across the whole width of the tree: what a drop on it
    /// lights.
    pub line: egui::Rect,
    /// Whether its status was clicked.
    pub status: bool,
}

/// Whether the folded or open row `id` is open: open until folded.
pub(super) fn is_open(ctx: &egui::Context, id: egui::Id) -> bool {
    egui::collapsing_header::CollapsingState::load_with_default_open(ctx, id, true).is_open()
}

/// Open the folded row `id`.
pub(super) fn open(ctx: &egui::Context, id: egui::Id) {
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ctx, id, true);
    state.set_open(true);
    state.store(ctx);
}

/// Whether the + key is pressed for the row whose response is `row`, a row
/// with no + of its own whose + is another row's: while it has the
/// keyboard, or while nothing has it and the row is `chosen`.
pub(super) fn plus_pressed(ui: &egui::Ui, row: &egui::Response, chosen: bool) -> bool {
    let ours = row.has_focus() || (chosen && ui.memory(|m| m.focused().is_none()));
    ours && plus_keys(ui)
}

/// The rows branch row `id` holds, `body`, drawn while it is open; folded,
/// it opens once something carried rests on it ([`super::drag`]), its row
/// being `line`.
pub(super) fn body(
    ui: &mut egui::Ui,
    id: egui::Id,
    line: egui::Rect,
    body: impl FnOnce(&mut egui::Ui),
) {
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let open = state.is_open();
    state.show_body_unindented(ui, body);
    // After the body, which keeps the state it was drawn with.
    if !open {
        super::drag::open_after_rest(ui, id, line);
    }
}

/// The room a section's heading leaves above itself, with its hairline:
/// the five parts of the tree seen as five.
fn section_gap(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), SECTION_GAP),
        egui::Sense::hover(),
    );
    let x = ui.max_rect().x_range();
    ui.painter().hline(
        x,
        rect.center().y.round() + 0.5,
        egui::Stroke::new(1.0, theme::egui_color(theme::border())),
    );
}

/// The colours a row is lit in: selected, on the accent's tint with the
/// accent down its left edge, as a list's selected row is; under the
/// pointer, on the hover's shade, quieter. The setup the view shows is told
/// by its name's weight, not by light: the selection is the only lit row.
fn light(ui: &egui::Ui, line: egui::Rect, selected: bool, hovered: bool) {
    widgets::list_row_background(ui, line, selected, hovered);
    #[cfg(test)]
    if selected {
        ui.data_mut(|d| {
            d.get_temp_mut_or_default::<Vec<egui::Rect>>(egui::Id::new("tree-lit"))
                .push(line);
        });
    }
}

/// The colour of a row's picture: quiet, in the text's own colour for the
/// setup shown and for the row selected.
fn picture_color(look: Look, selected: bool) -> egui::Color32 {
    match look {
        Look::Fault => theme::egui_color(theme::err()),
        Look::Off => theme::egui_color(theme::text_4()),
        Look::Shown => theme::egui_color(theme::text_1()),
        Look::Plain if selected => theme::egui_color(theme::text_2()),
        Look::Plain => theme::egui_color(theme::text_3()),
    }
}

/// A row's name as text, in its style and look.
fn name_text(style: Style, look: Look, name: &str) -> egui::RichText {
    let text = match style {
        Style::Section => widgets::section_label(name),
        Style::Title => widgets::medium(name, theme::TEXT_BASE)
            .family(egui::FontFamily::Name(theme::SEMIBOLD.into()))
            .color(theme::egui_color(theme::text_1())),
        Style::Group => {
            widgets::medium(name, theme::TEXT_SM).color(theme::egui_color(theme::text_3()))
        }
        Style::Note => egui::RichText::new(name)
            .size(theme::TEXT_SM)
            .color(theme::egui_color(theme::text_3())),
        Style::Item => egui::RichText::new(name)
            .size(theme::TEXT_BASE)
            .color(theme::egui_color(theme::text_1())),
    };
    match look {
        Look::Plain => text,
        Look::Shown => text.family(egui::FontFamily::Name(theme::SEMIBOLD.into())),
        Look::Fault => text.color(theme::egui_color(theme::err())),
        Look::Off => text
            .color(theme::egui_color(theme::text_4()))
            .strikethrough(),
    }
}

/// A piece of the second rank laid out: its size, and how it is drawn.
struct Laid {
    piece: Piece,
    width: f32,
    galley: std::sync::Arc<egui::Galley>,
}

/// The text a piece of the second rank is drawn in.
fn rank_text(rank: &Rank) -> egui::RichText {
    let quiet = theme::egui_color(theme::text_3());
    match rank {
        Rank::Words(t) | Rank::Layout(t) | Rank::Bar(_, t) => {
            egui::RichText::new(t).size(theme::TEXT_SM).color(quiet)
        }
        Rank::Figure(t) => widgets::mono(t, theme::TEXT_SM).color(quiet),
        Rank::Pill(t) => widgets::medium(t, theme::TEXT_XS).color(quiet),
        Rank::Warn(t) => widgets::medium(t, theme::TEXT_XS).color(widgets::Level::Warn.color()),
    }
}

/// The room a piece takes beyond its text's.
fn rank_extra(rank: &Rank) -> f32 {
    match rank {
        Rank::Pill(_) | Rank::Warn(_) => 12.0,
        Rank::Layout(_) => 12.0 + 4.0,
        Rank::Bar(..) => ROW_BAR.x + 4.0,
        Rank::Words(_) | Rank::Figure(_) => 0.0,
    }
}

fn galley(ui: &egui::Ui, text: egui::RichText, width: f32) -> std::sync::Arc<egui::Galley> {
    egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        width,
        egui::TextStyle::Body,
    )
}

/// What a test reads of what the tree drew this frame: each piece drawn
/// and where, each text and where, and each + shown.
#[cfg(test)]
fn record(ui: &egui::Ui, piece: &str, rect: egui::Rect, text: Option<&str>) {
    ui.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<(String, egui::Rect)>>(egui::Id::new("tree-pieces-drawn"))
            .push((piece.to_string(), rect));
        if let Some(text) = text.filter(|t| !t.is_empty()) {
            d.get_temp_mut_or_default::<Vec<(String, egui::Rect)>>(egui::Id::new(
                "tree-texts-drawn",
            ))
            .push((text.to_string(), rect));
        }
    });
}

#[cfg(not(test))]
fn record(_: &egui::Ui, _: &str, _: egui::Rect, _: Option<&str>) {}

/// A new frame of the tree: what the tests read of the last is let go.
pub(super) fn begin(ui: &egui::Ui) {
    #[cfg(test)]
    ui.data_mut(|d| {
        for key in ["tree-pieces-drawn", "tree-texts-drawn"] {
            d.insert_temp::<Vec<(String, egui::Rect)>>(egui::Id::new(key), Vec::new());
        }
        for key in ["tree-plusses-shown", "tree-lit"] {
            d.insert_temp::<Vec<egui::Rect>>(egui::Id::new(key), Vec::new());
        }
    });
    #[cfg(not(test))]
    let _ = ui;
}

/// Draw `row`, a section's heading with the room above it, across the
/// tree's whole width.
pub(super) fn row(ui: &mut egui::Ui, mut row: Row<'_>) -> Drawn {
    if row.style == Style::Section {
        section_gap(ui);
    }
    let height = row.style.height();
    let (line, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let line = egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), line.y_range());
    let hovered = ui.rect_contains_pointer(line) && !egui::DragAndDrop::has_any_payload(ui.ctx());
    // A row lights and takes a click only where the click does something
    // seen on it: a note never, a heading that folds only by its fold.
    let selectable = row.style != Style::Note && !row.folds;
    light(ui, line, row.selected && selectable, hovered && selectable);

    // The columns, from the left: the twisty, the picture, the name; from
    // the right: the +, the status, the second rank.
    let left = line.left() + PAD + f32::from(row.depth) * INDENT;
    let twisty =
        egui::Rect::from_min_size(egui::pos2(left, line.top()), egui::vec2(TWISTY, height));
    let picture = (row.style == Style::Item || row.style == Style::Note && row.kind.is_some())
        .then(|| egui::Rect::from_min_size(twisty.right_top(), egui::vec2(PICTURE, height)));
    let name_left = picture.map_or(twisty.right() + 2.0, |p| p.right());
    let plus = egui::Rect::from_min_size(
        egui::pos2(line.right() - PAD - PLUS, line.center().y - PLUS / 2.0),
        egui::vec2(PLUS, PLUS),
    );
    let has_status = row.style == Style::Item;
    let status = egui::Rect::from_min_max(
        egui::pos2(plus.left() - 4.0 - STATUS, line.top()),
        egui::pos2(plus.left() - 4.0, line.bottom()),
    );
    // The right end of what the name and the second rank may take.
    let end = if has_status {
        status.left()
    } else {
        plus.left()
    } - 4.0;

    // The twisty, or the playhead's mark in its room.
    let id = row.id;
    if row.branch {
        twisty_button(ui, id, twisty, (row.style, row.folds, hovered));
    } else if row.playhead {
        playhead_mark(ui, twisty.center());
    }
    if let (Some(rect), Some(kind)) = (picture, row.kind) {
        let at = egui::pos2(rect.left() + 1.0, rect.center().y);
        let color = picture_color(row.look, row.selected);
        let size = if row.style == Style::Note {
            theme::TEXT_SM
        } else {
            ICON_SIZE
        };
        let drawn = ui.painter().text(
            at,
            egui::Align2::LEFT_CENTER,
            kind.icon().glyph(),
            egui::FontId::proportional(size),
            color,
        );
        record(ui, "picture", drawn, None);
    }

    // What the name says: a section's count after it, an empty group's
    // *none*, an operation's place before it.
    let number = row.number.map(|n| {
        galley(
            ui,
            widgets::mono(format!("{n}."), theme::TEXT_SM)
                .color(theme::egui_color(theme::text_4())),
            f32::INFINITY,
        )
    });
    let after = match (row.style, row.count) {
        // Folded, how many it holds; open, they are in sight.
        (Style::Section, Some(n)) if n > 0 && !is_open(ui.ctx(), row.id) => {
            Some(widgets::mono(n.to_string(), theme::TEXT_XS))
        }
        (Style::Group, Some(0)) => Some(egui::RichText::new("none").size(theme::TEXT_SM).italics()),
        _ => None,
    }
    .map(|t| {
        galley(
            ui,
            t.color(theme::egui_color(theme::text_4())),
            f32::INFINITY,
        )
    });
    let name = galley(ui, name_text(row.style, row.look, &row.name), f32::INFINITY);

    // The second rank, laid out; the leftmost give way until the name fits.
    let mut laid: Vec<Laid> = std::mem::take(&mut row.rank)
        .into_iter()
        .map(|piece| {
            let galley = galley(ui, rank_text(&piece.rank), f32::INFINITY);
            let width = galley.size().x + rank_extra(&piece.rank);
            Laid {
                piece,
                width,
                galley,
            }
        })
        .collect();
    let lead = number.as_ref().map_or(0.0, |g| g.size().x + 4.0);
    let trail = after.as_ref().map_or(0.0, |g| g.size().x + 6.0);
    let room = (end - name_left - lead - trail).max(0.0);
    let mut gave_way: Vec<String> = Vec::new();
    while !laid.is_empty() {
        let taken: f32 = laid.iter().map(|l| l.width + GAP).sum();
        if name.size().x + taken <= room {
            break;
        }
        let gone = laid.remove(0);
        gave_way.push(match &gone.piece.hover {
            Some(h) => format!("{}: {h}", gone.piece.rank.words()),
            None => gone.piece.rank.words().to_string(),
        });
    }
    let taken: f32 = laid.iter().map(|l| l.width + GAP).sum();
    let name_room = (room - taken).max(0.0);
    let name = if name.size().x > name_room {
        galley(ui, name_text(row.style, row.look, &row.name), name_room)
    } else {
        name
    };

    // The row's own response, from the twisty to the status: it selects, or
    // for a heading that folds folds, opens its menu and is carried.
    let reach = egui::Rect::from_x_y_ranges(twisty.right()..=end, line.y_range());
    let label = row.label();
    let sense = match (row.folds, row.branch) {
        // Clicked, it folds; the keyboard reaches it to fold it.
        (true, true) => egui::Sense::click(),
        // Nothing to fold: its menu alone, and the keyboard passes it by.
        (true, false) => egui::Sense::CLICK,
        _ if selectable => egui::Sense::click(),
        _ => egui::Sense::hover(),
    };
    let mut response = ui.interact(reach, id.with("row"), sense);
    if row.folds && row.branch && response.clicked() {
        let mut state =
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
        state.toggle(ui);
        state.store(ui.ctx());
    }
    let selected = row.selected;
    let described: Vec<&str> = laid.iter().map(|l| l.piece.rank.words()).collect();
    response.widget_info(|| {
        if row.folds {
            egui::WidgetInfo::labeled(egui::WidgetType::CollapsingHeader, true, &label)
        } else if selectable {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, &label)
        } else {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &label)
        }
    });
    if row.folds && row.branch {
        let open = is_open(ui.ctx(), id);
        ui.ctx()
            .accesskit_node_builder(response.id, |n| n.set_expanded(open));
    }
    if !described.is_empty() {
        let words = described.join(", ");
        ui.ctx()
            .accesskit_node_builder(response.id, |n| n.set_description(words));
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            line.shrink(1.0),
            theme::RADIUS_SM,
            egui::Stroke::new(1.0, theme::egui_color(theme::accent())),
            egui::StrokeKind::Inside,
        );
    }

    // The name, with its place before it and its count after.
    let y = line.center().y;
    let mut x = name_left;
    if let Some(g) = number {
        let at = egui::pos2(x, y - g.size().y / 2.0);
        let rect = egui::Rect::from_min_size(at, g.size());
        x += g.size().x + 4.0;
        record(ui, "place", rect, Some(g.text()));
        ui.painter().galley(at, g, egui::Color32::PLACEHOLDER);
    }
    let at = egui::pos2(x, y - name.size().y / 2.0);
    let name_rect = egui::Rect::from_min_size(at, name.size());
    let piece = if row.look == Look::Shown {
        "name shown"
    } else {
        "name"
    };
    record(ui, piece, name_rect, Some(name.text()));
    x += name.size().x;
    ui.painter().galley(at, name, egui::Color32::PLACEHOLDER);
    if let Some(g) = after {
        let at = egui::pos2(x + 6.0, y - g.size().y / 2.0);
        record(
            ui,
            "count",
            egui::Rect::from_min_size(at, g.size()),
            Some(g.text()),
        );
        ui.painter().galley(at, g, egui::Color32::PLACEHOLDER);
    }

    // The second rank, right-aligned against the status's column.
    let mut right = end;
    let mut over_piece: Option<String> = None;
    let pointer = ui.ctx().pointer_hover_pos();
    for l in laid.into_iter().rev() {
        let rect = egui::Rect::from_min_max(
            egui::pos2(right - l.width, line.top()),
            egui::pos2(right, line.bottom()),
        );
        right -= l.width + GAP;
        if pointer.is_some_and(|p| rect.contains(p)) {
            over_piece.clone_from(&l.piece.hover);
        }
        draw_rank(ui, id, rect, l);
    }

    // The status, in its column.
    let mut status_clicked = false;
    if let Some(draw) = row.status.take() {
        record(ui, "status", status, None);
        status_clicked = ui
            .scope_builder(
                egui::UiBuilder::new().max_rect(status).layout(
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                ),
                draw,
            )
            .inner;
    }

    // What hovering it says: the piece under the pointer's, else the name's,
    // with what gave way.
    let hover = over_piece.or_else(|| {
        let mut lines: Vec<String> = row.hover.iter().cloned().collect();
        lines.extend(gave_way);
        (!lines.is_empty()).then(|| lines.join("\n"))
    });
    // A heading with nothing to fold says nothing either: only its + and
    // its menu answer the pointer.
    let quiet = row.folds && !row.branch;
    if let Some(text) = hover.filter(|_| !quiet) {
        response = response.on_hover_text(text);
    }

    // The + at the right end.
    if let Some(adds) = row.adds.take() {
        let at_rest = match row.style {
            Style::Section => true,
            Style::Group => row.count == Some(0),
            _ => false,
        };
        plus_button(
            ui,
            (id, plus),
            (adds, at_rest, row.keyed),
            (&response, hovered || selected, selected),
        );
    }

    Drawn {
        row: response,
        line,
        status: status_clicked,
    }
}

/// A piece of the second rank, `l`, drawn in `rect` on the row `id`.
fn draw_rank(ui: &egui::Ui, id: egui::Id, rect: egui::Rect, l: Laid) {
    let painter = ui.painter();
    let g = l.galley;
    let y = rect.center().y;
    let text_at = |x: f32| egui::pos2(x, y - g.size().y / 2.0);
    let words = l.piece.rank.words().to_string();
    match &l.piece.rank {
        Rank::Words(_) | Rank::Figure(_) => {
            let at = text_at(rect.left());
            record(
                ui,
                "rank",
                egui::Rect::from_min_size(at, g.size()),
                Some(&words),
            );
            painter.galley(at, g, egui::Color32::PLACEHOLDER);
        }
        Rank::Pill(_) | Rank::Warn(_) => {
            let pill = egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width(), 16.0));
            if let Rank::Warn(_) = l.piece.rank {
                painter.rect_filled(
                    pill,
                    theme::RADIUS_SM,
                    Tint {
                        rgb: theme::warn(),
                        alpha: 0.12,
                    }
                    .color(),
                );
            } else {
                painter.rect_stroke(
                    pill,
                    8.0,
                    egui::Stroke::new(1.0, theme::egui_color(theme::border_strong())),
                    egui::StrokeKind::Inside,
                );
            }
            record(ui, "rank", pill, Some(&words));
            painter.galley(
                pill.center() - g.size() / 2.0,
                g,
                egui::Color32::PLACEHOLDER,
            );
        }
        Rank::Layout(_) => {
            let icon = painter.text(
                egui::pos2(rect.left(), y),
                egui::Align2::LEFT_CENTER,
                Icon::Layout.glyph(),
                egui::FontId::proportional(theme::TEXT_SM),
                theme::egui_color(theme::text_3()),
            );
            record(ui, "picture", icon, None);
            let at = text_at(rect.right() - g.size().x);
            record(
                ui,
                "rank",
                egui::Rect::from_min_size(at, g.size()),
                Some(&words),
            );
            painter.galley(at, g, egui::Color32::PLACEHOLDER);
        }
        Rank::Bar(share, _) => {
            let track =
                egui::Rect::from_min_size(egui::pos2(rect.left(), y - ROW_BAR.y / 2.0), ROW_BAR);
            crate::progress::row_track(ui, track, *share);
            record(ui, "bar", track, None);
            // A bar to a screen reader too, saying how far it has got.
            let said = words.clone();
            ui.interact(track, id.with("bar"), egui::Sense::hover())
                .widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, true, &said)
                });
            let at = text_at(rect.right() - g.size().x);
            record(
                ui,
                "rank",
                egui::Rect::from_min_size(at, g.size()),
                Some(&words),
            );
            painter.galley(at, g, egui::Color32::PLACEHOLDER);
        }
    }
}

/// A row's twisty, in `rect`: a chevron, down while open, which folds and
/// opens it; bright while the pointer is over it. On a heading that only
/// `folds`, the row is the fold: the chevron brightens while the pointer is
/// anywhere on the row (`hovered`), and takes no keyboard of its own, the row
/// taking it to fold.
fn twisty_button(
    ui: &mut egui::Ui,
    id: egui::Id,
    rect: egui::Rect,
    (style, folds, hovered): (Style, bool, bool),
) {
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let sense = if folds {
        egui::Sense::CLICK
    } else {
        egui::Sense::click()
    };
    let r = ui.interact(rect, id.with("twisty"), sense);
    let lit = folds && hovered;
    if r.clicked() {
        state.toggle(ui);
        state.store(ui.ctx());
    }
    let open = state.is_open();
    let color = if r.hovered() || lit {
        theme::egui_color(theme::text_1())
    } else {
        theme::egui_color(theme::text_4())
    };
    let size = if style == Style::Item {
        ICON_SIZE - 2.0
    } else {
        TWISTY_SIZE
    };
    let icon = if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    let drawn = ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        icon.glyph(),
        egui::FontId::proportional(size),
        color,
    );
    record(ui, "twisty", drawn, None);
}

/// What the playhead's mark on an operation's row says, on hovering it.
pub(crate) const PLAYHEAD_HERE: &str = "the playhead is in this operation";

/// The playhead's mark, centred on `at`: the timeline's playhead in small,
/// a head pointing down on a line down the row, in the accent as the
/// timeline's is, which says what it is on hovering. It stands at the row's
/// left, the status at its right, so the two are never read as one; a twisty
/// there is a chevron in quiet text, this a line in colour.
fn playhead_mark(ui: &mut egui::Ui, at: egui::Pos2) {
    let rect = egui::Rect::from_center_size(at, egui::vec2(7.0, 16.0));
    let color = theme::egui_color(theme::accent());
    let painter = ui.painter();
    painter.add(egui::Shape::convex_polygon(
        vec![
            rect.left_top(),
            rect.right_top(),
            egui::pos2(rect.center().x, rect.top() + 5.0),
        ],
        color,
        egui::Stroke::NONE,
    ));
    painter.vline(
        rect.center().x,
        rect.top() + 4.0..=rect.bottom(),
        egui::Stroke::new(1.5, color),
    );
    record(ui, "playhead", rect, None);
    let r = ui.interact(
        rect.expand(3.0),
        ui.id().with("playhead-mark"),
        egui::Sense::hover(),
    );
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, PLAYHEAD_HERE));
    r.on_hover_text(PLAYHEAD_HERE);
}
/// The + of the row `row`, `id` and in `rect`: drawn at rest where `at_rest`,
/// else while the row is `lit` (hovered or selected) or either has the
/// keyboard; there for the pointer and Tab all the same. It adds what `adds`
/// says when clicked, pressed with Space or Enter, or on the + key
/// ([`plus_key`]); a menu it opens is gone through with the arrows and Enter.
fn plus_button(
    ui: &mut egui::Ui,
    (id, rect): (egui::Id, egui::Rect),
    (adds, at_rest, keyed): (Adds<'_>, bool, bool),
    (row, lit, chosen): (&egui::Response, bool, bool),
) {
    let plus = ui.interact(rect, id.with("plus"), egui::Sense::click());
    let about = adds.about().to_string();
    plus.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &about));
    let menu_open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&plus));
    let shown =
        at_rest || lit || plus.hovered() || plus.has_focus() || row.has_focus() || menu_open;
    if shown {
        let painter = ui.painter();
        if plus.is_pointer_button_down_on() {
            painter.rect_filled(rect, theme::RADIUS_SM, theme::press_overlay().color());
        } else if plus.hovered() || menu_open {
            painter.rect_filled(rect, theme::RADIUS_SM, theme::hover_overlay().color());
        }
        if plus.has_focus() {
            painter.rect_stroke(
                rect,
                theme::RADIUS_SM,
                egui::Stroke::new(1.0, theme::egui_color(theme::accent())),
                egui::StrokeKind::Inside,
            );
        }
        let color = if plus.hovered() {
            theme::egui_color(theme::text_1())
        } else {
            theme::egui_color(theme::text_2())
        };
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            Icon::Plus.glyph(),
            egui::FontId::proportional(16.0),
            color,
        );
        record(ui, "plus", rect, None);
        #[cfg(test)]
        ui.data_mut(|d| {
            d.get_temp_mut_or_default::<Vec<egui::Rect>>(egui::Id::new("tree-plusses-shown"))
                .push(rect);
        });
    }
    let plus = plus.on_hover_text(&about);
    let key = keyed || plus_key(ui, chosen, row, &plus);
    match adds {
        Adds::One(_, add) => {
            if plus.clicked() || key {
                add();
            }
        }
        Adds::Menu(_, items) => {
            if key {
                egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&plus));
                plus.request_focus();
            }
            egui::Popup::menu(&plus).show(items);
        }
    }
}

/// Whether the + key, or the = key it shares on many keyboards, is pressed
/// for a row whose response is `row` and whose + is `plus`: while either has
/// the keyboard, or while nothing has it and the row is `chosen`.
fn plus_key(ui: &egui::Ui, chosen: bool, row: &egui::Response, plus: &egui::Response) -> bool {
    let ours =
        row.has_focus() || plus.has_focus() || (chosen && ui.memory(|m| m.focused().is_none()));
    ours && plus_keys(ui)
}

/// Whether the + key, or the = key it shares on many keyboards, is pressed.
fn plus_keys(ui: &egui::Ui) -> bool {
    ui.input(|i| {
        !i.modifiers.command
            && !i.modifiers.alt
            && (i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals))
    })
}
