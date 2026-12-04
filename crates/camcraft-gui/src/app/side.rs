//! The left column: the job's tree above, and what the setup showing has run
//! below, with a divider between them that can be dragged.
//!
//! The tree takes the height its rows need, and no more, so a small job
//! leaves no tall empty tree; up to the share of the column its divider was
//! last dragged to, so a large one scrolls rather than pushing everything
//! below out of sight. Where the divider was dragged to is kept with the
//! rest of the window's layout, the panels' widths among it, in what egui
//! remembers between sessions.

use eframe::egui;

use crate::browser::{BrowserAction, Tree};

/// The share of the column the tree may take until its divider is dragged.
const SHARE: f32 = 0.6;

/// The least the tree is given, in points: its four groups' rows.
const TREE_LEAST: f32 = 96.0;

/// The least left below the tree, in points: the run's banner and the
/// playback controls.
const BELOW_LEAST: f32 = 180.0;

/// How tall the divider's handle is, in points: the gap between the tree and
/// what is below it.
const HANDLE: f32 = 8.0;

/// The tree, drawn by `tree` at the top of `ui`, as tall as its rows need up
/// to the share of the column its divider allows, with the divider below it:
/// what is drawn in `ui` after takes the rest. What the tree asks the app to
/// do.
pub(super) fn tree_above(
    ui: &mut egui::Ui,
    tree: impl FnOnce(&mut egui::Ui) -> Tree,
) -> Vec<BrowserAction> {
    let column = ui.available_rect_before_wrap();
    let share_id = egui::Id::new("tree-share");
    let needs_id = egui::Id::new("tree-needs");
    let share = ui
        .data_mut(|d| d.get_persisted::<f32>(share_id))
        .unwrap_or(SHARE);
    let needs = ui.data(|d| d.get_temp::<f32>(needs_id));
    let (height, most) = tree_height(column.height(), share, needs);

    let rect = egui::Rect::from_min_size(column.min, egui::vec2(column.width(), height));
    let drawn = ui
        .scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("browser")
                .auto_shrink([false, false])
                .show(ui, tree)
                .inner
        })
        .inner;
    // Drawn with what it needs now: the next frame fits it.
    if needs != Some(drawn.height) {
        ui.data_mut(|d| d.insert_temp(needs_id, drawn.height));
        ui.ctx().request_repaint();
    }

    // The divider, in the gap below the tree: dragged, it says how far down
    // the tree may reach, whatever its rows need now.
    let gap = egui::Rect::from_min_size(
        egui::pos2(column.left(), rect.bottom()),
        egui::vec2(column.width(), HANDLE),
    );
    let handle = ui.interact(gap, ui.id().with("tree-divider"), egui::Sense::drag());
    if handle.dragged()
        && let Some(at) = handle.interact_pointer_pos()
        && column.height() > 0.0
    {
        let reach = (at.y - column.top()).clamp(TREE_LEAST.min(most), most);
        ui.data_mut(|d| d.insert_persisted(share_id, reach / column.height()));
    }
    let visuals = &ui.style().visuals.widgets;
    let stroke = if handle.dragged() {
        visuals.active.fg_stroke
    } else if handle.hovered() {
        visuals.hovered.fg_stroke
    } else {
        visuals.noninteractive.bg_stroke
    };
    if handle.hovered() || handle.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }
    ui.painter().hline(column.x_range(), gap.center().y, stroke);
    ui.advance_cursor_after_rect(gap);
    // Where the divider is, for a picture to drag it.
    #[cfg(all(test, feature = "ui-snapshots"))]
    ui.data_mut(|d| d.insert_temp(egui::Id::new("tree-divider"), gap));
    drawn.actions
}

/// How tall the tree is in a column `column` tall, its divider at `share` of
/// it, its rows needing `needs` where that is known; and the most the
/// divider lets it be: what is below keeps [`BELOW_LEAST`] where the column
/// has room for both.
fn tree_height(column: f32, share: f32, needs: Option<f32>) -> (f32, f32) {
    let most = (column - BELOW_LEAST - HANDLE).max(TREE_LEAST).min(column);
    let reach = (column * share).clamp(TREE_LEAST.min(most), most);
    let height = needs.map_or(reach, |n| n.min(reach));
    (height.max(0.0), most)
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    /// A small job's tree is as tall as its rows; a large one's reaches as
    /// far as its divider lets it, and what is below keeps its room.
    #[test]
    fn the_tree_takes_what_its_rows_need_up_to_its_share() {
        // A small job, a tall column: no empty tree.
        assert_eq!(tree_height(1000.0, SHARE, Some(150.0)).0, 150.0);
        // A large job: as far as the share.
        assert_eq!(tree_height(1000.0, SHARE, Some(900.0)).0, 600.0);
        // Dragged down as far as it goes: what is below keeps its least.
        let (h, most) = tree_height(1000.0, 0.99, Some(2000.0));
        assert_eq!(h, most);
        assert_eq!(most, 1000.0 - BELOW_LEAST - HANDLE);
        // Dragged up to nothing: the tree keeps its least.
        assert_eq!(tree_height(1000.0, 0.0, Some(2000.0)).0, TREE_LEAST);
        // Before its rows are measured, as far as the share.
        assert_eq!(tree_height(1000.0, SHARE, None).0, 600.0);
        // A column too short for both: the tree keeps its least and no more
        // than the column.
        assert_eq!(tree_height(200.0, SHARE, Some(500.0)).0, TREE_LEAST);
        assert!(tree_height(50.0, SHARE, Some(500.0)).0 <= 50.0);
    }
}
