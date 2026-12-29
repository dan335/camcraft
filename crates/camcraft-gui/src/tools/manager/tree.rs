//! The manager's folder tree: a row for each folder, nested, that selects it,
//! takes a tool dropped on it, and renames, adds to or deletes it.

use std::collections::HashMap;

use camcraft_session::library::system::{SYSTEM, is_system};
use camcraft_session::library::{Folder, FolderPath};
use eframe::egui;

use super::{LOCKED, Message, ToolDrag, ToolManager};
use camcraft_ui::field;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Icon, list_row_background};

/// Something done in the folder tree, applied once it has been drawn.
pub(super) enum TreeAction {
    Select(FolderPath),
    NewIn(FolderPath),
    StartRename(FolderPath),
    Rename(FolderPath, String),
    /// The rename ended with nothing renamed: why, where a name was refused.
    CancelRename(Option<String>),
    Delete(FolderPath),
    Drop(ToolDrag, FolderPath),
}

impl ToolManager {
    /// The folder tree, with the top of the library first.
    pub(super) fn folders(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_space(theme::SPACE_2);
            ui.label(widgets::section_label("Folders")).on_hover_text(
                "Drag a tool onto a folder to move it there. Right-click a folder for more.",
            );
            let locked = is_system(&self.folder);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let r = ui.add_enabled_ui(!locked, |ui| {
                    widgets::icon_button(
                        ui,
                        Icon::FolderPlus,
                        "a new folder inside the one selected",
                    )
                    .on_disabled_hover_text(LOCKED)
                });
                if r.inner.clicked() {
                    let parent = self.folder.clone();
                    self.new_folder(&parent);
                }
            });
        });
        ui.add_space(theme::SPACE_2);
        let mut actions = Vec::new();
        ui.spacing_mut().item_spacing.y = 0.0;
        // Of the tools the table would list there, so that a search says which
        // folders have what is looked for.
        let counts = self.counts();
        let root = &self.library.edited;
        folder_row(
            ui,
            (root, root, &counts),
            &mut Vec::new(),
            &self.folder,
            &mut self.renaming,
            &mut actions,
        );
        for action in actions {
            self.apply(action);
        }
    }

    pub(super) fn apply(&mut self, action: TreeAction) {
        match &action {
            TreeAction::NewIn(p)
            | TreeAction::StartRename(p)
            | TreeAction::Rename(p, _)
            | TreeAction::Delete(p)
                if is_system(p) =>
            {
                self.message = Some(Message::err(LOCKED.into()));
                return;
            }
            _ => {}
        }
        match action {
            TreeAction::Select(path) => {
                if !is_system(&path) {
                    self.own_folder.clone_from(&path);
                }
                if self.folder != path {
                    self.folder = path;
                    self.select(None);
                }
            }
            TreeAction::NewIn(path) => self.new_folder(&path),
            TreeAction::StartRename(path) => self.renaming = Some(path),
            TreeAction::Rename(path, to) => {
                self.renaming = None;
                match self.library.edit().rename(&path, &to) {
                    Ok(new) => {
                        let moved = |p: &mut FolderPath| {
                            if p.starts_with(&path) {
                                p.splice(..path.len(), new.iter().cloned());
                            }
                        };
                        moved(&mut self.folder);
                        moved(&mut self.own_folder);
                        if let Some((f, _)) = self.selected.as_mut() {
                            moved(f);
                        }
                    }
                    Err(e) => self.message = Some(Message::err(e.to_string())),
                }
            }
            TreeAction::CancelRename(why) => {
                self.renaming = None;
                if let Some(why) = why {
                    self.message = Some(Message::err(why));
                }
            }
            TreeAction::Delete(path) => {
                if self.library.edited.at(&path).is_some_and(|f| f.count() > 0) {
                    self.confirm_delete = Some(path);
                } else {
                    self.delete_folder(&path);
                }
            }
            TreeAction::Drop(drag, to) => self.move_tool(&drag.folder, &drag.name, &to),
        }
    }
}

/// How many tools are listed in each folder and those inside it.
type Counts = HashMap<FolderPath, usize>;

/// One folder's row in the tree, then the folders inside it: `folder`, in
/// the library `root`, with how many tools each has listed.
fn folder_row(
    ui: &mut egui::Ui,
    (root, folder, counts): (&Folder, &Folder, &Counts),
    path: &mut FolderPath,
    selected: &FolderPath,
    renaming: &mut Option<FolderPath>,
    actions: &mut Vec<TreeAction>,
) {
    let depth = path.len();
    let open_id = ui.make_persistent_id(("tool-folder", &*path));
    let mut open = ui
        .data_mut(|d| d.get_persisted::<bool>(open_id))
        .unwrap_or(true);

    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme::CONTROL_SM + 2.0),
        egui::Sense::click(),
    );
    let is = *selected == *path;
    let dropping = !is_system(path) && response.dnd_hover_payload::<ToolDrag>().is_some();
    list_row_background(ui, rect, is, response.hovered());
    if dropping {
        ui.painter().rect_stroke(
            rect,
            theme::RADIUS_SM,
            egui::Stroke::new(1.5, theme::egui_color(theme::accent())),
            egui::StrokeKind::Inside,
        );
    }
    // Truncating a float of a few folders deep to pixels.
    #[allow(clippy::cast_precision_loss)]
    let indent = theme::SPACE_3 + depth as f32 * theme::SPACE_5;
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(
                rect.with_min_x(rect.left() + indent)
                    .shrink2(egui::vec2(0.0, 1.0)),
            )
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.spacing_mut().item_spacing.x = theme::SPACE_2;
    // The open-close chevron, where there is something to open.
    if folder.folders.is_empty() {
        row.add_space(14.0 + theme::SPACE_2);
    } else {
        let chevron = if open {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        };
        let r = row.add(
            egui::Label::new(chevron.text(14.0).color(theme::egui_color(theme::text_3())))
                .sense(egui::Sense::click()),
        );
        if r.clicked() {
            open = !open;
            ui.data_mut(|d| d.insert_persisted(open_id, open));
        }
    }
    folder_name(&mut row, (root, counts), path, is, renaming, actions);
    folder_actions(&response, path, actions);

    if open {
        // The System library first, above the person's own folders.
        let mut subs: Vec<_> = folder.folders.iter().collect();
        if path.is_empty() {
            subs.sort_by_key(|(name, _)| name.as_str() != SYSTEM);
        }
        for (name, sub) in subs {
            path.push(name.clone());
            folder_row(ui, (root, sub, counts), path, selected, renaming, actions);
            path.pop();
        }
    }
}

/// A folder's name and how many tools it has listed, or the field renaming it:
/// the keyboard in it as it starts, a name the library refuses refused there
/// with its reason, and the rename over once the field is left.
fn folder_name(
    row: &mut egui::Ui,
    (root, counts): (&Folder, &Counts),
    path: &FolderPath,
    is: bool,
    renaming: &mut Option<FolderPath>,
    actions: &mut Vec<TreeAction>,
) {
    if renaming.as_ref() == Some(path) {
        let id = row.id().with(("rename folder", path));
        let name = path.last().cloned().unwrap_or_default();
        let (mut renamed, mut refused) = (false, None);
        row.add(
            field::checked(name, |to| {
                // Tried on a copy, for the library's own reason where it
                // refuses.
                if let Err(e) = root.clone().rename(path, to) {
                    refused = Some(format!("'{to}' was not taken: {e}"));
                    return Err(e.to_string());
                }
                actions.push(TreeAction::Rename(path.clone(), to.to_string()));
                renamed = true;
                Ok(())
            })
            .id(id)
            .width(140.0),
        );
        let has = row.memory(|m| m.has_focus(id));
        let had = row.data(|d| d.get_temp::<bool>(id.with("had")).unwrap_or(false));
        row.data_mut(|d| d.insert_temp(id.with("had"), has));
        if !has {
            if had {
                row.data_mut(|d| d.remove_temp::<bool>(id.with("had")));
                if !renamed {
                    actions.push(TreeAction::CancelRename(refused));
                }
            } else {
                row.memory_mut(|m| m.request_focus(id));
            }
        }
    } else {
        let name = path.last().map_or("Library", String::as_str);
        let count = counts.get(path).copied().unwrap_or(0);
        let color = match (is, count) {
            (true, _) => theme::text_1(),
            (_, 0) => theme::text_4(),
            _ => theme::text_2(),
        };
        row.add(
            egui::Label::new(egui::RichText::new(name).color(theme::egui_color(color)))
                .truncate()
                .selectable(false),
        );
        row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(theme::SPACE_3);
            ui.label(
                widgets::mono(count.to_string(), theme::TEXT_XS)
                    .color(theme::egui_color(theme::text_4())),
            );
        });
    }
}

/// What dropping a tool on a folder's row, clicking it, and its menu do.
fn folder_actions(response: &egui::Response, path: &FolderPath, actions: &mut Vec<TreeAction>) {
    if response.clicked() {
        actions.push(TreeAction::Select(path.clone()));
    }
    // The System library takes no tools, and has no names or folders to change.
    if is_system(path) {
        if path.len() == 1 {
            response.clone().on_hover_text(
                "Common bits, built in and read-only. Copy one into your own folders \
                 to change it.",
            );
        }
        return;
    }
    if let Some(drag) = response.dnd_release_payload::<ToolDrag>() {
        actions.push(TreeAction::Drop((*drag).clone(), path.clone()));
    }
    if response.double_clicked() && !path.is_empty() {
        actions.push(TreeAction::StartRename(path.clone()));
    }
    response.context_menu(|ui| {
        if ui.button("New folder inside").clicked() {
            actions.push(TreeAction::NewIn(path.clone()));
            ui.close();
        }
        if !path.is_empty() {
            if ui.button("Rename").clicked() {
                actions.push(TreeAction::StartRename(path.clone()));
                ui.close();
            }
            ui.separator();
            if ui
                .button(egui::RichText::new("Delete").color(theme::egui_color(theme::err())))
                .clicked()
            {
                actions.push(TreeAction::Delete(path.clone()));
                ui.close();
            }
        }
    });
}
