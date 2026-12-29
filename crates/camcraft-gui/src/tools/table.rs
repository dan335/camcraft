//! The tool table the manager and the picker share: its rows, the cells of a
//! tool's figures, and its column headers.

use eframe::egui;

use crate::tools::list::{Column, Order};
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Icon};

/// A table of tools, as the library lists them: rows that answer `sense`, the one
/// selected on `--accent-subtle` as the folder selected is, rather than the heavier
/// `--selection`. The columns and rows are the caller's.
pub fn tool_table<'a>(
    ui: &'a mut egui::Ui,
    id: &str,
    sense: egui::Sense,
) -> egui_extras::TableBuilder<'a> {
    ui.visuals_mut().selection.bg_fill = theme::accent_subtle().color();
    egui_extras::TableBuilder::new(ui)
        .id_salt(id)
        .striped(false)
        .sense(sense)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
}

/// The start of a row's first cell: an amber edge on the row when it is
/// `selected`, as a list row has, and the room after it.
pub fn selected_edge(ui: &mut egui::Ui, selected: bool) {
    if selected {
        let r = ui.max_rect();
        ui.painter().rect_filled(
            egui::Rect::from_min_max(r.left_top(), egui::pos2(r.left() + 2.0, r.bottom())),
            0.0,
            theme::egui_color(theme::accent()),
        );
    }
    ui.add_space(theme::SPACE_3);
}

/// A figure in a table: mono, the value to compare.
pub fn number(text: String) -> egui::Label {
    egui::Label::new(widgets::mono(text, theme::TEXT_SM).color(theme::egui_color(theme::text_1())))
}

/// Secondary text in a table, cut short to its column.
pub fn dim(text: String) -> egui::Label {
    egui::Label::new(widgets::hint_text(text)).truncate()
}

/// Column `by`'s header: the small uppercase label and its unit, lowercase as
/// units are written. A click anywhere on it orders the table by it, and a
/// second the other way round ([`Order::click`]); an arrow shows which way.
/// Its words are at the right where `right`, over figures.
pub fn column_header(
    ui: &mut egui::Ui,
    label: &str,
    unit: Option<&str>,
    by: Column,
    order: &mut Order,
    right: bool,
) {
    let rect = ui.max_rect();
    let id = ui.id().with(("sort by", label));
    let r = ui.interact(rect, id, egui::Sense::click());
    let name = format!("Sort by {}", label.to_lowercase());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name));
    let on = order.by == by;
    let mut text = widgets::section_label(label);
    if on || r.hovered() {
        text = text.color(theme::egui_color(theme::text_1()));
    }
    let mut parts = vec![text];
    if let Some(u) = unit {
        parts.push(widgets::mono(u, theme::TEXT_XS).color(theme::egui_color(theme::text_4())));
    }
    if on {
        let arrow = if order.down {
            Icon::ChevronDown
        } else {
            Icon::ChevronUp
        };
        parts.push(arrow.text(12.0).color(theme::egui_color(theme::accent())));
    }
    let layout = if right {
        // Laid out from the right, so added last part first.
        parts.reverse();
        egui::Layout::right_to_left(egui::Align::Center)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    };
    ui.with_layout(layout, |ui| {
        ui.spacing_mut().item_spacing.x = theme::SPACE_2;
        for part in parts {
            ui.add(
                egui::Label::new(part)
                    .selectable(false)
                    .sense(egui::Sense::empty()),
            );
        }
    });
    if r.on_hover_text(name).clicked() {
        order.click(by);
    }
    // The hairline under the header row.
    ui.painter().hline(
        rect.x_range(),
        rect.bottom(),
        egui::Stroke::new(1.0, theme::egui_color(theme::border())),
    );
}
