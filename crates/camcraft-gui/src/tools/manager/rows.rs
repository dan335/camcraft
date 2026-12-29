//! The manager's table of tools: where it is, what it is narrowed to, what can
//! be done to the tool selected, and a row for each tool, ordered by the
//! column chosen.

use std::collections::HashMap;

use camcraft_session::library::system::is_system;
use camcraft_session::library::{FolderPath, folder_label};
use eframe::egui;

use super::{COPY_OUT, ToolDrag, ToolManager, breadcrumb, copy_out_hint};
use crate::machines::tool_table::loaded_on;
use crate::tools::drawing::kind_name;
use crate::tools::list::{self, Column, Key, Listed, Order, ROW, folder_cell, tool_cell};
use crate::tools::table::{column_header, dim, number, selected_edge, tool_table};
use camcraft_ui::field::choice;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Icon, Size, Variant};

/// Something done to a tool's row, applied once the table has been drawn.
enum RowAction {
    Select(FolderPath, String),
    Move(FolderPath, String, FolderPath),
    Duplicate(FolderPath, String),
    Delete(FolderPath, String),
}

impl ToolManager {
    /// Every tool of the library, with the first number a machine has it
    /// loaded under.
    fn listed(&self) -> Vec<Listed<'_>> {
        let every = self.library.edited.walk().into_iter();
        every
            .map(|(folder, name, tool)| Listed {
                number: loaded_on(&self.loaded_in, name, tool)
                    .first()
                    .map(|(_, n)| *n),
                folder,
                name,
                tool,
            })
            .collect()
    }

    /// How many tools each folder has of what the table is narrowed to.
    pub(super) fn counts(&self) -> HashMap<FolderPath, usize> {
        let mut found = self.listed();
        found.retain(|t| self.filters.wants(t));
        list::counts(&found)
    }

    /// Whether a tool of `folder` is listed: it is in the folder showing, or,
    /// with `below`, in one inside it.
    fn is_here(&self, folder: &[String], below: bool) -> bool {
        folder == self.folder || (below && folder.starts_with(&self.folder))
    }

    /// The table, `key` pressed for it.
    pub(super) fn table(&mut self, ui: &mut egui::Ui, key: Option<Key>) {
        let all_folders = self.library.edited.folder_paths();
        if self.library.edited.at(&self.folder).is_none() {
            self.folder = Vec::new();
        }
        // Where we are, and whether the folders inside show too.
        ui.horizontal(|ui| {
            breadcrumb(ui, &self.folder);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                choice::toggle(ui, &mut self.include_subfolders, "Include subfolders");
            });
        });
        ui.add_space(theme::SPACE_2);

        // Taken out while the tools, which borrow the library, are listed.
        let mut filters = std::mem::take(&mut self.filters);
        let mut order = self.order;
        let every = self.listed();
        let mut rows = every.clone();
        rows.retain(|t| self.is_here(&t.folder, self.include_subfolders));
        filters.choices(ui, "library", &rows);
        let all = rows.len();
        rows.retain(|t| filters.wants(t));
        let shown = rows.len();
        // How many there are to find in the rest of the library.
        let elsewhere = every.iter().filter(|t| filters.wants(t)).count() - shown;
        order.sort(&mut rows);

        // The keyboard's row, by its place in the order shown.
        let at = self.selected.as_ref().and_then(|(f, n)| {
            rows.iter()
                .position(|t| t.folder == *f && t.name == n.as_str())
        });
        let to = key.and_then(|k| list::step(k, at, shown));
        let moved = to
            .and_then(|i| rows.get(i))
            .map(|t| (t.folder.clone(), t.name.to_string()));
        let scroll = to.or(at.filter(|_| self.scroll > 0));

        let mut actions = Vec::new();
        self.selection_bar(ui, &all_folders, &mut actions, |ui| {
            filters.tally(ui, shown, all);
        });
        let empty = rows.is_empty();
        if !empty {
            self.tool_rows(ui, rows, scroll, &all_folders, &mut order, &mut actions);
        }
        self.filters = filters;
        self.order = order;
        self.scroll = self.scroll.saturating_sub(1);
        if self.scroll > 0 {
            ui.ctx().request_repaint();
        }
        if empty {
            self.empty_table(ui, elsewhere);
        }
        if let Some((folder, name)) = moved {
            actions.push(RowAction::Select(folder, name));
        }
        for action in actions {
            self.apply_row(action);
        }
    }

    /// What can be done to the tool selected, only while one is, and `tally`
    /// at the end of the line.
    fn selection_bar(
        &self,
        ui: &mut egui::Ui,
        all_folders: &[FolderPath],
        actions: &mut Vec<RowAction>,
        tally: impl FnOnce(&mut egui::Ui),
    ) {
        // In a narrow window the buttons have a line of their own, that wraps.
        let narrow = ui.available_width() < NARROW;
        let mut tally = Some(tally);
        if narrow && let Some(tally) = tally.take() {
            ui.horizontal(tally);
        }
        let line = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(narrow);
        let size = egui::vec2(ui.available_width(), theme::CONTROL_MD);
        ui.allocate_ui_with_layout(size, line, |ui| {
            let Some((folder, name)) = &self.selected else {
                if let Some(tally) = tally {
                    tally(ui);
                }
                return;
            };
            if is_system(folder) {
                if widgets::button(ui, Variant::Ghost, Size::Sm, Some(Icon::Copy), COPY_OUT)
                    .on_hover_text(copy_out_hint(&self.own_folder()))
                    .clicked()
                {
                    actions.push(RowAction::Duplicate(folder.clone(), name.clone()));
                }
            } else {
                if widgets::button(ui, Variant::Ghost, Size::Sm, Some(Icon::Copy), "Duplicate")
                    .clicked()
                {
                    actions.push(RowAction::Duplicate(folder.clone(), name.clone()));
                }
                let moving = widgets::button(
                    ui,
                    Variant::Ghost,
                    Size::Sm,
                    Some(Icon::FolderInput),
                    "Move to…",
                );
                egui::Popup::menu(&moving).show(|ui| {
                    for path in all_folders {
                        if path != folder
                            && !is_system(path)
                            && ui.button(folder_label(path)).clicked()
                        {
                            let (from, name) = (folder.clone(), name.clone());
                            actions.push(RowAction::Move(from, name, path.clone()));
                            ui.close();
                        }
                    }
                });
                if widgets::button(ui, Variant::Danger, Size::Sm, Some(Icon::Trash), "Delete")
                    .clicked()
                {
                    actions.push(RowAction::Delete(folder.clone(), name.clone()));
                }
            }
            if let Some(tally) = tally {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // In a row of its own, so that it reads from the left.
                    ui.horizontal(tally);
                });
            }
        });
        ui.add_space(theme::SPACE_2);
    }

    /// What shows in place of the table when no tool is listed: why, and the ways
    /// to add one, or to look further, where `elsewhere` tools of the rest of
    /// the library are what is looked for.
    fn empty_table(&mut self, ui: &mut egui::Ui, elsewhere: usize) {
        if !self.filters.is_empty() {
            let (mut everywhere, mut clear) = (false, false);
            let detail = "No tool in this folder matches your search and filters.";
            widgets::empty_state(ui, Icon::Search, "Nothing matches", detail, |ui| {
                if elsewhere > 0 {
                    let show = format!("Show {elsewhere} in the whole library");
                    everywhere =
                        widgets::button(ui, Variant::Secondary, Size::Md, None, &show).clicked();
                }
                clear =
                    widgets::button(ui, Variant::Ghost, Size::Md, None, "Clear filters").clicked();
            });
            if everywhere {
                self.folder = Vec::new();
                self.include_subfolders = true;
            }
            if clear {
                self.filters.clear();
            }
            return;
        }
        let mut new = false;
        let mut import = false;
        let locked = is_system(&self.folder);
        let detail = "Add a tool, or import a tool maker's CSV library.";
        widgets::empty_state(ui, Icon::Folder, "No tools here", detail, |ui| {
            if locked {
                return;
            }
            new = widgets::button(
                ui,
                Variant::Secondary,
                Size::Md,
                Some(Icon::Plus),
                "New tool",
            )
            .clicked();
            import = widgets::button(
                ui,
                Variant::Secondary,
                Size::Md,
                Some(Icon::Upload),
                "Import…",
            )
            .clicked();
        });
        if new {
            self.new_tool();
        }
        self.import_requested |= import;
    }

    /// The table of `rows`, whose headers set `order` when clicked, scrolled to
    /// row `scroll`; what is done to the rows is put in `actions`.
    fn tool_rows(
        &self,
        ui: &mut egui::Ui,
        rows: Vec<Listed<'_>>,
        scroll: Option<usize>,
        all_folders: &[FolderPath],
        order: &mut Order,
        actions: &mut Vec<RowAction>,
    ) {
        let m = self.measure;
        // Which folder a tool is in, and its number, only where some row has one,
        // and only where there is room beside the name.
        let wide = ui.available_width() >= NARROW;
        let with = With {
            folder: wide && rows.iter().any(|t| t.folder != self.folder),
            number: wide && rows.iter().any(|t| t.number.is_some()),
            kind: wide,
        };
        let exact = egui_extras::Column::exact;
        let mut table = tool_table(ui, "tools-table", egui::Sense::click_and_drag())
            .column(egui_extras::Column::remainder().at_least(100.0).clip(true));
        if with.number {
            table = table.column(exact(52.0));
        }
        if with.kind {
            table = table.column(exact(72.0).clip(true));
        }
        table = table.column(exact(60.0));
        if with.kind {
            table = table.column(exact(68.0));
        }
        if with.folder {
            table = table.column(exact(104.0).clip(true));
        }
        if let Some(row) = scroll {
            table = table.scroll_to_row(row, Some(egui::Align::Center));
        }
        table
            .header(theme::CONTROL_MD, |mut header| {
                header.col(|ui| {
                    ui.add_space(theme::SPACE_3);
                    column_header(ui, "Name", None, Column::Name, order, false);
                });
                if with.number {
                    header.col(|ui| column_header(ui, "T", None, Column::Number, order, false));
                }
                if with.kind {
                    header.col(|ui| column_header(ui, "Type", None, Column::Type, order, false));
                }
                header.col(|ui| column_header(ui, "Ø", Some(m.unit()), Column::Size, order, true));
                if with.kind {
                    header.col(|ui| {
                        column_header(ui, "Flutes", None, Column::Flutes, order, true);
                    });
                }
                if with.folder {
                    header.col(|ui| {
                        ui.add_space(theme::SPACE_3);
                        column_header(ui, "Folder", None, Column::Folder, order, false);
                    });
                }
            })
            .body(|body| {
                body.rows(ROW, rows.len(), |row| {
                    if let Some(tool) = rows.get(row.index()) {
                        self.tool_row(row, tool, with, all_folders, actions);
                    }
                });
            });
    }

    /// One tool's row: its cells, then what a click, a drag or its menu does.
    fn tool_row(
        &self,
        mut row: egui_extras::TableRow<'_, '_>,
        listed: &Listed<'_>,
        with: With,
        all_folders: &[FolderPath],
        actions: &mut Vec<RowAction>,
    ) {
        let m = self.measure;
        let right = egui::Layout::right_to_left(egui::Align::Center);
        let Listed {
            folder, name, tool, ..
        } = listed;
        let is = self
            .selected
            .as_ref()
            .is_some_and(|(f, n)| f == folder && n == name);
        row.set_selected(is);
        row.col(|ui| {
            selected_edge(ui, is);
            tool_cell(ui, name, tool, is, false);
        });
        if with.number {
            row.col(|ui| {
                let on = loaded_on(&self.loaded_in, name, tool);
                let Some((_, n)) = on.first() else {
                    return;
                };
                let more = if on.len() > 1 { "+" } else { "" };
                let every: Vec<String> = on.iter().map(|(on, n)| format!("T{n} on {on}")).collect();
                ui.add(number(format!("T{n}{more}")))
                    .on_hover_text(every.join("\n"));
            });
        }
        if with.kind {
            row.col(|ui| {
                ui.add(dim(kind_name(tool.kind).to_string()).selectable(false));
            });
        }
        row.col(|ui| {
            ui.with_layout(right, |ui| ui.add(number(m.number(tool.diameter, 2))))
                .inner
                .on_hover_text(list::Size::of(tool.diameter).to_string());
        });
        if with.kind {
            row.col(|ui| {
                let n = tool.flutes.map_or_else(|| "–".into(), |f| f.to_string());
                ui.with_layout(right, |ui| ui.add(number(n)));
            });
        }
        if with.folder {
            row.col(|ui| {
                // From the folder showing, which the rows are all in.
                folder_cell(ui, folder.get(self.folder.len()..).unwrap_or_default());
            });
        }

        // The row both clicks and drags onto a folder.
        let r = row.response();
        let drag = ToolDrag {
            folder: folder.clone(),
            name: (*name).to_string(),
        };
        r.dnd_set_drag_payload(drag);
        if r.dragged() {
            widgets::drag_label(&r.ctx, name, egui::FontId::monospace(theme::TEXT_SM));
        }
        if r.clicked() || r.secondary_clicked() {
            actions.push(RowAction::Select(folder.clone(), (*name).to_string()));
        }
        r.context_menu(|ui| {
            if is_system(folder) {
                if ui.button(COPY_OUT).clicked() {
                    actions.push(RowAction::Duplicate(folder.clone(), (*name).to_string()));
                    ui.close();
                }
                return;
            }
            if ui.button("Duplicate").clicked() {
                actions.push(RowAction::Duplicate(folder.clone(), (*name).to_string()));
                ui.close();
            }
            ui.menu_button("Move to", |ui| {
                for path in all_folders {
                    if path != folder && !is_system(path) && ui.button(folder_label(path)).clicked()
                    {
                        actions.push(RowAction::Move(
                            folder.clone(),
                            (*name).to_string(),
                            path.clone(),
                        ));
                        ui.close();
                    }
                }
            });
            ui.separator();
            if ui.button(widgets::error_text("Delete")).clicked() {
                actions.push(RowAction::Delete(folder.clone(), (*name).to_string()));
                ui.close();
            }
        });
    }

    fn apply_row(&mut self, action: RowAction) {
        match action {
            RowAction::Select(folder, name) => self.select(Some((folder, name))),
            RowAction::Move(from, name, to) => self.move_tool(&from, &name, &to),
            RowAction::Duplicate(folder, name) => self.duplicate(&folder, &name),
            RowAction::Delete(folder, name) => self.delete(&folder, &name),
        }
    }
}

/// Which columns that not every list has are shown.
#[derive(Clone, Copy)]
struct With {
    folder: bool,
    number: bool,
    /// The type and the flutes.
    kind: bool,
}

/// The least width with room for every column, and for the buttons and the
/// tally on one line.
const NARROW: f32 = 480.0;
