//! Drag and drop in the tree ([decision 0094]): what may be carried, where
//! it may be let go and what that does, and how a drag looks while it goes.
//!
//! A drop does what the matching command does, by the same code, as one step
//! to undo ([`crate::document::Carry`]). A row says what a drop on it would
//! do given what is carried: go between rows (a line), go into the row (the
//! row lit), or not go, with why, said by the pointer and, let go there, in
//! the log. A row that means nothing for what is carried lights nothing, and
//! the pointer says *not here*.
//!
//! [decision 0094]: ../../../../docs/decisions/0094-tree-groups-and-drag-and-drop.md

use eframe::egui;

use super::Edit;
use crate::document::{Carry, Document};
use camcraft_ui::{theme, widgets};

/// What is carried.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Dragged {
    /// A stock, by its layout and its name.
    Stock(String, String),
    /// A model laid in a layout, by the layout and its place in the layout's
    /// list.
    Laid(String, usize),
    /// One of the job's models, from the Models group.
    Model(String),
    Layout(String),
    /// An operation, by its setup and its place.
    Operation(String, usize),
    Setup(String),
}

impl Dragged {
    /// Whether Ctrl drops a copy of it rather than it.
    fn copies(&self) -> bool {
        matches!(
            self,
            Dragged::Stock(..) | Dragged::Laid(..) | Dragged::Operation(..)
        )
    }
}

/// What is carried, and what it is called by the pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Carried {
    pub what: Dragged,
    pub label: String,
}

/// Row `r` as something to carry: `what`, called `label` by the pointer. A
/// drag starts once the pointer has moved a few points, so a click still
/// selects the row.
pub(super) fn carry(r: egui::Response, what: Dragged, label: String) -> egui::Response {
    let r = r.interact(egui::Sense::drag());
    r.dnd_set_drag_payload(Carried { what, label });
    r
}

/// What letting go over a row would do.
pub(super) enum Drop {
    /// Go between rows, before the row or after it where `after`: a line
    /// there.
    Line { after: bool, edit: Edit },
    /// Go into the row: the row lit.
    Into(Edit),
    /// Not go, for this reason, said by the pointer.
    Refused(String),
}

/// What the rows said of the drag this frame: whether one would take it,
/// and why one would not.
#[derive(Debug, Clone, Default)]
struct Said {
    pass: u64,
    taken: bool,
    refused: Option<String>,
    /// The row that said, which the carried label stands clear of.
    row: Option<egui::Rect>,
}

fn said_id() -> egui::Id {
    egui::Id::new("tree drop said")
}

/// The drag as nothing has said of it yet this frame.
pub(super) fn begin(ctx: &egui::Context) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        d.insert_temp(
            said_id(),
            Said {
                pass,
                ..Said::default()
            },
        );
    });
}

/// Whether Ctrl (Cmd on a Mac) asks for a copy.
fn copying(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.modifiers.ctrl || i.modifiers.command)
}

/// Row `line` as somewhere to let go of what is carried, `accept` saying what
/// that would do given what it is, whether the pointer is over the row's
/// lower half, and whether it is moved or copied. Draws where it would go;
/// the edit, once let go: the move, or the refusal, to be said.
pub(super) fn drop_on(
    ui: &egui::Ui,
    line: egui::Rect,
    accept: impl FnOnce(&Dragged, bool, Carry) -> Option<Drop>,
) -> Option<Edit> {
    let ctx = ui.ctx();
    let carried = egui::DragAndDrop::payload::<Carried>(ctx)?;
    let pointer = ctx.pointer_interact_pos()?;
    if !line.contains(pointer) {
        return None;
    }
    let carry = if copying(ctx) && carried.what.copies() {
        Carry::Copy
    } else {
        Carry::Move
    };
    let drop = accept(&carried.what, pointer.y > line.center().y, carry)?;
    let accent = theme::egui_color(theme::accent());
    let edit = match drop {
        Drop::Line { after, edit } => {
            let y = if after { line.bottom() } else { line.top() };
            ui.painter()
                .hline(line.x_range(), y, egui::Stroke::new(2.0, accent));
            edit
        }
        Drop::Into(edit) => {
            ui.painter().rect_stroke(
                line,
                theme::RADIUS_SM,
                egui::Stroke::new(1.5, accent),
                egui::StrokeKind::Inside,
            );
            edit
        }
        Drop::Refused(why) => Edit::Refused(why),
    };
    ctx.data_mut(|d| {
        let said = d.get_temp_mut_or_default::<Said>(said_id());
        said.row = Some(line);
        match &edit {
            Edit::Refused(why) => said.refused = Some(why.clone()),
            _ => said.taken = true,
        }
    });
    if !ctx.input(|i| i.pointer.any_released()) {
        return None;
    }
    egui::DragAndDrop::clear_payload(ctx);
    Some(edit)
}

/// The place an item at `from` goes to when let go before item `index`, or
/// after it where `after`, in the same list: `None` where it would stay.
pub(super) fn to_in_list(from: usize, index: usize, after: bool) -> Option<usize> {
    let gap = index + usize::from(after);
    let to = if gap > from { gap - 1 } else { gap };
    (to != from).then_some(to)
}

/// What is carried, named by the pointer over everything, with a copy's
/// mark while Ctrl is held and why not where the row under it refuses it;
/// the pointer says *not here* where nothing would take it. Near the top or
/// the foot of the tree, the tree scrolls.
pub(super) fn end(ui: &egui::Ui) {
    let ctx = ui.ctx();
    let Some(carried) = egui::DragAndDrop::payload::<Carried>(ctx) else {
        return;
    };
    let said = ctx
        .data(|d| d.get_temp::<Said>(said_id()))
        .filter(|s| s.pass == ctx.cumulative_pass_nr())
        .unwrap_or_default();
    let copy = copying(ctx) && carried.what.copies();
    let font = theme::font(ui.style(), egui::TextStyle::Body);
    // Clear of the row under the pointer, so what it is on stays readable;
    // where no row said anything, of a row's height about the pointer.
    let clip = ui.clip_rect();
    let row = said.row.unwrap_or_else(|| {
        let half = ui.spacing().interact_size.y * 0.6;
        ctx.pointer_interact_pos().map_or(egui::Rect::NOTHING, |p| {
            egui::Rect::from_x_y_ranges(clip.x_range(), p.y - half..=p.y + half)
        })
    });
    widgets::drag_label_marked(
        ctx,
        (&carried.label, font),
        (copy, said.refused.as_deref()),
        Some((row, clip)),
    );
    ctx.set_cursor_icon(match (said.taken, copy) {
        (false, _) => egui::CursorIcon::NotAllowed,
        (true, true) => egui::CursorIcon::Copy,
        (true, false) => egui::CursorIcon::Grabbing,
    });
    scroll_near_edges(ui);
}

/// How near the top or the foot of the tree the pointer scrolls it, in
/// points, and how far each frame.
const EDGE: f32 = 24.0;
const SCROLL: f32 = 8.0;

fn scroll_near_edges(ui: &egui::Ui) {
    let ctx = ui.ctx();
    let Some(p) = ctx.pointer_interact_pos() else {
        return;
    };
    let clip = ui.clip_rect();
    if !clip.x_range().contains(p.x) {
        return;
    }
    let by = if p.y < clip.top() + EDGE {
        SCROLL
    } else if p.y > clip.bottom() - EDGE {
        -SCROLL
    } else {
        return;
    };
    ui.scroll_with_delta(egui::vec2(0.0, by));
    ctx.request_repaint();
}

/// How long the pointer rests over a folded group, carrying something,
/// before it opens, in seconds.
const REST: f64 = 0.6;

/// Open folded group `id`, whose row is `head`, once the pointer has rested
/// over it this long carrying something.
pub(super) fn open_after_rest(ui: &egui::Ui, id: egui::Id, head: egui::Rect) {
    let ctx = ui.ctx();
    if egui::DragAndDrop::payload::<Carried>(ctx).is_none() {
        return;
    }
    let over = ctx
        .pointer_interact_pos()
        .is_some_and(|p| head.y_range().contains(p.y) && ui.max_rect().x_range().contains(p.x));
    if !over {
        return;
    }
    let (now, pass) = (ctx.input(|i| i.time), ctx.cumulative_pass_nr());
    let key = egui::Id::new("tree rest");
    // Where the pointer rests, since when, and as of which frame: a rest on
    // another group, or one left a frame or more ago, starts again.
    let since = ctx.data_mut(|d| {
        let rest = d.get_temp_mut_or_insert_with(key, || (id, now, pass));
        if rest.0 != id || rest.2 + 1 < pass {
            *rest = (id, now, pass);
        }
        rest.2 = pass;
        rest.1
    });
    if now - since >= REST {
        let mut state =
            egui::collapsing_header::CollapsingState::load_with_default_open(ctx, id, true);
        state.set_open(true);
        state.store(ctx);
    } else {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(REST - (now - since)));
    }
}

// ---- what each row takes ----------------------------------------------------

/// What the row of one of the job's models, `name`, at `index`, takes:
/// another of them, put before or after it.
pub(super) fn onto_model(index: usize, what: &Dragged, after: bool, d: &Document) -> Option<Drop> {
    let Dragged::Model(m) = what else {
        return None;
    };
    let from = d.job.models.iter().position(|x| &x.name == m)?;
    let to = to_in_list(from, index, after)?;
    Some(Drop::Line {
        after,
        edit: Edit::MoveModelTo(m.clone(), to),
    })
}

/// What layout `layout`'s row, at `index`, takes: another layout, put
/// before or after it; a stock or a model laid in another layout, moved or
/// copied into it; one of the job's models, laid in it.
pub(super) fn onto_layout(
    (layout, index): (&str, usize),
    what: &Dragged,
    (after, carry): (bool, Carry),
    d: &Document,
) -> Option<Drop> {
    match what {
        Dragged::Layout(l) => {
            let from = d.job.layouts.iter().position(|x| &x.name == l)?;
            let to = to_in_list(from, index, after)?;
            Some(Drop::Line {
                after,
                edit: Edit::MoveLayoutTo(l.clone(), to),
            })
        }
        _ => into_layout(layout, what, carry, d),
    }
}

/// What layout `layout`, or one of its groups, takes into it: a stock or a
/// model laid in another layout, moved or copied, at the end; one of the
/// job's models, laid in it as *Add model* does.
pub(super) fn into_layout(
    layout: &str,
    what: &Dragged,
    carry: Carry,
    d: &Document,
) -> Option<Drop> {
    match what {
        Dragged::Stock(from, stock) if from != layout => {
            Some(match d.stock_move_refused(from, stock, layout, carry) {
                Some(why) => Drop::Refused(why),
                None => Drop::Into(Edit::MoveStock {
                    from: (from.clone(), stock.clone()),
                    to: (layout.to_string(), None),
                    carry,
                }),
            })
        }
        Dragged::Laid(from, index) if from != layout => {
            Some(match d.laid_move_refused(from, *index, layout) {
                Some(why) => Drop::Refused(why),
                None => Drop::Into(Edit::MoveLaid {
                    from: (from.clone(), *index),
                    to: layout.to_string(),
                    carry,
                }),
            })
        }
        Dragged::Model(m) => Some(Drop::Into(Edit::AddPart(layout.to_string(), m.clone()))),
        _ => None,
    }
}

/// What a layout's Stocks group takes: a stock of another layout.
pub(super) fn into_stocks(
    layout: &str,
    what: &Dragged,
    carry: Carry,
    d: &Document,
) -> Option<Drop> {
    matches!(what, Dragged::Stock(..))
        .then(|| into_layout(layout, what, carry, d))
        .flatten()
}

/// What a layout's Models group takes: a model laid in another layout, or
/// one of the job's models.
pub(super) fn into_models(
    layout: &str,
    what: &Dragged,
    carry: Carry,
    d: &Document,
) -> Option<Drop> {
    matches!(what, Dragged::Laid(..) | Dragged::Model(..))
        .then(|| into_layout(layout, what, carry, d))
        .flatten()
}

/// The words for a stock dropped among its own layout's: their order is
/// kept, as the first says the material and the blocks are numbered in it.
pub const STOCKS_KEEP_ORDER: &str = "a layout's stocks keep their order: the first says the material, and the blocks are \
     numbered in it";

/// What the row of stock `name`, `index` of layout `layout`, takes: a
/// stock of another layout, moved or copied there, before or after it. Its
/// own layout's others keep their order, and say so.
pub(super) fn onto_stock(
    (layout, name, index): (&str, &str, usize),
    what: &Dragged,
    (after, carry): (bool, Carry),
    d: &Document,
) -> Option<Drop> {
    let Dragged::Stock(from, stock) = what else {
        return None;
    };
    if from == layout && stock == name {
        return None;
    }
    if from == layout {
        return Some(Drop::Refused(STOCKS_KEEP_ORDER.into()));
    }
    Some(match d.stock_move_refused(from, stock, layout, carry) {
        Some(why) => Drop::Refused(why),
        None => Drop::Line {
            after,
            edit: Edit::MoveStock {
                from: (from.clone(), stock.clone()),
                to: (layout.to_string(), Some(index + usize::from(after))),
                carry,
            },
        },
    })
}

/// The words for a model laid in a layout dropped among the layout's own:
/// their order is kept, as a sheet lays them in it.
pub const MODELS_KEEP_ORDER: &str =
    "a layout's models keep their order: a sheet arranges them in that order";

/// What the row of the model laid in layout `layout` at `index` takes:
/// another model of its own layout keeps its place, and says why.
pub(super) fn onto_laid((layout, index): (&str, usize), what: &Dragged) -> Option<Drop> {
    match what {
        Dragged::Laid(from, i) if from == layout && *i != index => {
            Some(Drop::Refused(MODELS_KEEP_ORDER.into()))
        }
        _ => None,
    }
}

/// What setup `setup`'s row, at `index`, with `count` operations, takes:
/// another setup, put before or after it; an operation, moved or copied to
/// its end; a layout, placed in it as *Add place* places one.
pub(super) fn onto_setup(
    (setup, index, count): (&str, usize, usize),
    what: &Dragged,
    (after, carry): (bool, Carry),
    d: &Document,
) -> Option<Drop> {
    match what {
        Dragged::Setup(s) => {
            let from = d.setup_index(s)?;
            let to = to_in_list(from, index, after)?;
            Some(Drop::Line {
                after,
                edit: Edit::MoveSetupTo(s.clone(), to),
            })
        }
        Dragged::Operation(from, i) => {
            Some(match d.operation_carry_refused((from, *i), setup, carry) {
                Some(why) => Drop::Refused(why),
                None => Drop::Into(Edit::CarryOperation {
                    from: (from.clone(), *i),
                    to: (setup.to_string(), count),
                    carry,
                }),
            })
        }
        Dragged::Layout(l) => Some(match d.place_refused(setup, l) {
            Some(why) => Drop::Refused(why),
            None => Drop::Into(Edit::PlaceLayout(setup.to_string(), l.clone())),
        }),
        _ => None,
    }
}

/// What operation `index` of setup `setup` takes: an operation, moved or
/// copied before or after it.
pub(super) fn onto_operation(
    (setup, index): (&str, usize),
    what: &Dragged,
    (after, carry): (bool, Carry),
    d: &Document,
) -> Option<Drop> {
    let Dragged::Operation(from_setup, from) = what else {
        return None;
    };
    if let Some(why) = d.operation_carry_refused((from_setup, *from), setup, carry) {
        return Some(Drop::Refused(why));
    }
    let gap = index + usize::from(after);
    let to = if from_setup == setup && carry == Carry::Move {
        to_in_list(*from, index, after)?
    } else {
        gap
    };
    Some(Drop::Line {
        after,
        edit: Edit::CarryOperation {
            from: (from_setup.clone(), *from),
            to: (setup.to_string(), to),
            carry,
        },
    })
}
