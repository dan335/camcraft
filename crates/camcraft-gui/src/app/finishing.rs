//! What waits on the edit under way ([`camcraft_ui::field::pending`]): saving,
//! closing, generating, undoing, another job or another thing chosen. Asked
//! for before the panels are drawn, as a shortcut, the menu, the job tabs and
//! the tree are, each is done once the panels are, in the same frame: the
//! field being typed into, asked to finish, has taken what is typed by then.

use eframe::egui;

use super::App;
use crate::document::Level;
use camcraft_ui::field::pending;

/// Something waiting on what is typed being taken.
pub(super) type After = Box<dyn FnOnce(&mut App, &egui::Context)>;

impl App {
    /// Do `act` now, or, where a field is being typed into, once what is
    /// typed is taken, later in this frame. Where `leaving`, `act` takes the
    /// field away, as choosing another job does, and the field lets the
    /// keyboard go.
    pub(super) fn once_taken(
        &mut self,
        ctx: &egui::Context,
        leaving: bool,
        act: impl FnOnce(&mut App, &egui::Context) + 'static,
    ) {
        if pending::under_way(ctx) {
            pending::finish(ctx, leaving);
            self.after.push(Box::new(act));
        } else {
            act(self, ctx);
        }
    }

    /// At the frame's start: the window asked to close, what is typed is
    /// taken before the end of the frame asks about jobs not saved.
    pub(super) fn finish_before_closing(ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && pending::under_way(ctx) {
            pending::finish(ctx, false);
        }
    }

    /// Once the panels are drawn: what fields taken away refused, said in
    /// the job's log, and what waited on them, done.
    pub(super) fn after_fields(&mut self, ctx: &egui::Context) {
        let said = pending::take_said(ctx);
        match self.docs.get_mut(self.active) {
            Some(doc) => {
                for line in said {
                    doc.note(Level::Warn, line);
                }
            }
            None => self.log.extend(said.into_iter().map(|l| (Level::Warn, l))),
        }
        for act in std::mem::take(&mut self.after) {
            act(self, ctx);
        }
    }
}

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::indexing_slicing
)]
mod tests;
