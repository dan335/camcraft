//! What a model's panel offers to do to it beyond its settings: turn a face of
//! it up or down, clicked in the view, and split a file of several parts into
//! a model for each.

use eframe::egui;

use super::{PropAction, ViewPicks};
use crate::document::{Document, ModelSlot};
use crate::help::Help;
use crate::help::topics::model as topics;
use crate::picking::slots::Slot;
use crate::ui::widgets::{self, Size, Variant};

/// The actions of model `name`'s panel, in a row: Face up…, Face down…, each
/// waiting for a click on a face of it while armed and stopping at a second
/// click, and Split into its parts, where its file holds several.
pub(super) fn actions(
    ui: &mut egui::Ui,
    doc: &mut Document,
    name: &str,
    picks: ViewPicks<'_>,
    actions: &mut Vec<PropAction>,
) {
    let loaded = matches!(doc.models.get(name), Some(ModelSlot::Ready(..)));
    let parts = doc.splits_into(name);
    let mut split = false;
    ui.horizontal_wrapped(|ui| {
        for (down, label, topic) in [
            (false, "Face up…", &topics::FACE_UP),
            (true, "Face down…", &topics::FACE_DOWN),
        ] {
            let slot = Slot::FaceUp {
                model: name.to_string(),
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
        if parts > 1 {
            split = widgets::button(
                ui,
                Variant::Secondary,
                Size::Sm,
                None,
                &format!("Split into its {parts} parts"),
            )
            .help(&topics::SPLIT)
            .clicked();
        }
    });
    if split {
        doc.split_into_parts(name);
    }
}

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
