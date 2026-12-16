//! What a part's and a model's panels offer to do beyond their settings: turn
//! a face of a part up or down, clicked in the view, which turns it in its
//! layout; and split a model's file of several parts into a model for each.

use eframe::egui;

use super::{PropAction, ViewPicks};
use crate::document::{Document, ModelSlot};
use crate::help::Help;
use crate::help::topics::model as topics;
use crate::picking::slots::Slot;
use crate::ui::widgets::{self, Size, Variant};

/// The actions of layout `layout`'s part at `index`, of model `model`, in its
/// panel, in a row:
/// Face up…, Face down…, each waiting for a click on a face of it while armed
/// and stopping at a second click.
pub(super) fn faces(
    ui: &mut egui::Ui,
    doc: &Document,
    (layout, index, model): (&str, usize, &str),
    picks: ViewPicks<'_>,
    actions: &mut Vec<PropAction>,
) {
    let loaded = doc
        .job
        .layout(layout)
        .and_then(|l| l.parts.get(index))
        .and_then(|p| doc.part_slot(layout, index, p))
        .is_some_and(|s| matches!(s, ModelSlot::Ready(..)));
    ui.horizontal_wrapped(|ui| {
        for (down, label, topic) in [
            (false, "Face up…", &topics::FACE_UP),
            (true, "Face down…", &topics::FACE_DOWN),
        ] {
            let slot = Slot::FaceUp {
                layout: layout.to_string(),
                index,
                model: model.to_string(),
                down,
            };
            let armed = picks.armed == Some(&slot);
            let variant = if armed {
                Variant::Primary
            } else {
                Variant::Secondary
            };
            let r = ui
                .add_enabled_ui(loaded, |ui| {
                    widgets::button(ui, variant, Size::Sm, None, label)
                })
                .inner
                .help(topic);
            if r.clicked() {
                actions.push(if armed {
                    PropAction::Disarm
                } else {
                    PropAction::Arm(slot)
                });
            }
        }
    });
}

/// Split into its parts, on model `name`'s panel, where its file holds
/// several.
pub(super) fn split(ui: &mut egui::Ui, doc: &mut Document, name: &str) {
    let parts = doc.splits_into(name);
    if parts < 2 {
        return;
    }
    let split = widgets::button(
        ui,
        Variant::Secondary,
        Size::Sm,
        None,
        &format!("Split into its {parts} parts"),
    )
    .help(&topics::SPLIT)
    .clicked();
    if split {
        doc.split_into_parts(name);
    }
}

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
