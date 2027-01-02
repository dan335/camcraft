//! The edit under way: the one field being typed into, and what makes it
//! finish before anything reads the job or takes the field away.
//!
//! A field writes nothing until what is typed into it is taken, and it is
//! taken only where the field is drawn, which alone holds what the text is
//! read into. So whatever would read the job (save, generate, close) or take
//! the field away (another thing chosen in the tree, another tab, another
//! job) first asks whether an edit is [`under_way`]; where one is, it calls
//! [`finish`] and waits for the frame's panels to be drawn before it acts,
//! in the same frame. The field, drawn with the keyboard in it and asked to
//! finish, takes what is typed then, as Enter would; where it is about to be
//! taken away it also lets the keyboard go, and what it refuses is said in
//! the job's log ([`take_said`]), there being no field left to say it.
//!
//! A click elsewhere needs none of this: the field sees the press as it is
//! drawn and finishes there and then.

use eframe::egui;

/// A field with the keyboard in it, as it was last drawn.
#[derive(Debug, Clone, Copy)]
struct UnderWay {
    /// The field.
    id: egui::Id,
    /// Whether what it holds differs from what it was given.
    edited: bool,
    /// The pass it was last drawn in.
    pass: u64,
}

/// Asked of the field being typed into: finish, and whether it is about to
/// be taken away.
#[derive(Debug, Clone, Copy)]
struct Finish {
    leaving: bool,
    pass: u64,
}

fn under_way_id() -> egui::Id {
    egui::Id::new("field: under way")
}

fn finish_id() -> egui::Id {
    egui::Id::new("field: finish")
}

fn said_id() -> egui::Id {
    egui::Id::new("field: said")
}

fn showing_id() -> egui::Id {
    egui::Id::new("field: showing")
}

/// Something else is shown in a panel's fields, which are named for their
/// settings and not for whose they are: text refused in one before is not
/// shown in the same field of what is shown now.
pub fn shows_another(ctx: &egui::Context) {
    ctx.data_mut(|d| *d.get_temp_mut_or_default::<u64>(showing_id()) += 1);
}

/// How many times something else has been shown ([`shows_another`]): text
/// refused is of the showing it was typed in.
pub(super) fn showing(ctx: &egui::Context) -> u64 {
    ctx.data(|d| d.get_temp(showing_id())).unwrap_or_default()
}

/// The field `id` has the keyboard as it is drawn, what it holds `edited`
/// or not.
pub(super) fn typing(ctx: &egui::Context, id: egui::Id, edited: bool) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(under_way_id(), UnderWay { id, edited, pass }));
}

/// The field `id` no longer has the keyboard.
pub(super) fn done(ctx: &egui::Context, id: egui::Id) {
    ctx.data_mut(|d| {
        if d.get_temp::<UnderWay>(under_way_id())
            .is_some_and(|u| u.id == id)
        {
            d.remove::<UnderWay>(under_way_id());
        }
    });
}

/// The field being typed into, where one is: drawn with the keyboard in it
/// in this pass or the last, and having it still.
fn current(ctx: &egui::Context) -> Option<UnderWay> {
    let now = ctx.cumulative_pass_nr();
    let u = ctx.data(|d| d.get_temp::<UnderWay>(under_way_id()))?;
    let fresh = u.pass + 1 >= now;
    (fresh && ctx.memory(|m| m.has_focus(u.id))).then_some(u)
}

/// Whether a field is being typed into: an edit is under way, to be
/// [`finish`]ed before the job is read or the field taken away.
pub fn under_way(ctx: &egui::Context) -> bool {
    current(ctx).is_some()
}

/// Whether the field with the keyboard holds text typed into it and not
/// yet taken: its own undo, not the job's, is what Ctrl+Z means then.
pub fn edited(ctx: &egui::Context) -> bool {
    current(ctx).is_some_and(|u| u.edited)
}

/// Whether a text edit has the keyboard, a field's or another's: Escape
/// and the keys that edit text are its.
pub fn text_has_keyboard(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused())
        .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some())
}

/// Whether a text edit that writes as it is typed has the keyboard: one
/// not yet made a field (a formula's, a variable's), whose edit is not
/// finished until the keyboard leaves it. A field writes nothing until what
/// is typed is taken, so with one, or nothing, holding the keyboard, a
/// change is a finished edit.
pub fn writes_as_typed(ctx: &egui::Context) -> bool {
    let field = ctx
        .data(|d| d.get_temp::<UnderWay>(under_way_id()))
        .map(|u| u.id);
    ctx.memory(|m| m.focused())
        .is_some_and(|id| Some(id) != field && egui::TextEdit::load_state(ctx, id).is_some())
}

/// Whether the edits of this frame are finished, each to be a step to undo:
/// nothing dragged, and nothing typed into that writes as it is typed. A
/// field's commit, or the end of its drag, is a step of its own.
pub fn settled(ctx: &egui::Context) -> bool {
    ctx.dragged_id().is_none() && !writes_as_typed(ctx)
}

/// Ask the field being typed into to take what is typed when it is drawn
/// in this pass, before anything after the panels reads the job; and, where
/// `leaving`, to let the keyboard go, its field about to be taken away.
pub fn finish(ctx: &egui::Context, leaving: bool) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let leaving = leaving
            || d.get_temp::<Finish>(finish_id())
                .is_some_and(|f| f.pass == pass && f.leaving);
        d.insert_temp(finish_id(), Finish { leaving, pass });
    });
}

/// What the field being drawn is asked, where it is asked to finish in this
/// pass: `Some(leaving)`.
pub(super) fn asked(ctx: &egui::Context) -> Option<bool> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<Finish>(finish_id()))
        .filter(|f| f.pass == pass)
        .map(|f| f.leaving)
}

/// Whether the field `id`, drawn without the keyboard, lost it as it is
/// about to be taken away: it was being typed into, and is asked to finish
/// and leave in this pass. A press elsewhere takes the keyboard from it as
/// it is drawn, before it can see it is asked.
pub(super) fn leaving(ctx: &egui::Context, id: egui::Id) -> bool {
    asked(ctx) == Some(true)
        && ctx
            .data(|d| d.get_temp::<UnderWay>(under_way_id()))
            .is_some_and(|u| u.id == id)
}

/// Say in the job's log that what was typed into a field taken away was
/// refused: what was typed, why, and what still holds.
pub(super) fn say(ctx: &egui::Context, line: String) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<String>>(said_id())
            .push(line);
    });
}

/// What fields taken away refused, to go in the job's log.
pub fn take_said(ctx: &egui::Context) -> Vec<String> {
    ctx.data_mut(|d| d.remove_temp::<Vec<String>>(said_id()))
        .unwrap_or_default()
}
