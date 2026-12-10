//! The top of the window and the window with no job: the menu bar, the job
//! tabs with the libraries' and Settings' buttons at their end, and the start
//! screen.

use eframe::egui;

use super::{App, log_color};
use crate::browser;
use crate::document::{Document, Selection};
use crate::file_dialog::FileRequest;
use crate::ui::field::choice;
use crate::ui::theme;
use crate::ui::widgets::{self, Icon, Size, Variant};
use crate::worker::DocId;

impl App {
    pub(super) fn menu(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| self.file_menu(ui));
            ui.menu_button("Edit", |ui| self.edit_menu(ui));
            ui.menu_button("Add", |ui| self.add_menu(ui));
            ui.menu_button("View", |ui| self.view_menu(ui));
        });
    }

    /// Start, open, save and close jobs.
    fn file_menu(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let id = self.doc().map(|d| d.id);
        if ui.button("New").clicked() {
            self.once_taken(&ctx, true, |app, _| app.new_job());
            ui.close();
        }
        if ui.button("Open…").clicked() {
            self.dialog.open(FileRequest::OpenJobs);
            ui.close();
        }
        ui.add_enabled_ui(!self.recent.is_empty(), |ui| {
            ui.menu_button("Open Recent", |ui| {
                for path in self.recent.clone() {
                    if ui.button(path.display().to_string()).clicked() {
                        self.once_taken(&ctx, true, |app, ctx| app.open_job(ctx, path));
                        ui.close();
                    }
                }
            });
        });
        ui.separator();
        ui.add_enabled_ui(id.is_some(), |ui| {
            if ui.button("Save").clicked()
                && let Some(id) = id
            {
                self.once_taken(&ctx, false, move |app, _| app.save_job(id, None));
                ui.close();
            }
            if ui.button("Save As…").clicked()
                && let Some(id) = id
            {
                self.once_taken(&ctx, false, move |app, _| app.save_as(id));
                ui.close();
            }
            ui.separator();
            if ui.button("Close").clicked()
                && let Some(id) = id
            {
                self.once_taken(&ctx, true, move |app, _| app.close(id));
                ui.close();
            }
        });
    }

    /// Undo and redo the showing job's edits, each named for what it changes.
    fn edit_menu(&mut self, ui: &mut egui::Ui) {
        let (undo, redo) = self
            .doc()
            .map_or((None, None), |d| (d.undo_name(), d.redo_name()));
        let ctx = ui.ctx().clone();
        let keys =
            |key| ctx.format_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, key));
        let item = |ui: &mut egui::Ui, verb: &str, what: &Option<String>, keys: String| {
            let text = what
                .as_ref()
                .map_or(verb.to_string(), |w| format!("{verb} {w}"));
            ui.add_enabled(what.is_some(), egui::Button::new(text).shortcut_text(keys))
                .clicked()
        };
        if item(ui, "Undo", &undo, keys(egui::Key::Z)) {
            self.once_taken(&ctx, true, |app, ctx| app.undo(ctx));
            ui.close();
        }
        if item(ui, "Redo", &redo, keys(egui::Key::Y)) {
            self.once_taken(&ctx, true, |app, ctx| app.redo(ctx));
            ui.close();
        }
    }

    /// Whether the checks and the log show, and the theme. The libraries and
    /// Settings are buttons at the end of the tabs' line.
    fn view_menu(&mut self, ui: &mut egui::Ui) {
        if choice::toggle(ui, &mut self.checks_open, "Checks").clicked() {
            ui.close();
        }
        if choice::toggle(ui, &mut self.log_open, "Log").clicked() {
            ui.close();
        }
        ui.separator();
        ui.menu_button("Theme", |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (heading, choices) in crate::ui::themes::offered() {
                    if !heading.is_empty() {
                        ui.separator();
                        ui.label(widgets::hint_text(heading));
                    }
                    for c in choices {
                        let title = c.title();
                        ui.selectable_value(&mut self.settings.theme, c, title);
                    }
                }
            });
        });
    }

    /// Add to the showing job: models, a box, a stock, a setup, or an operation to the
    /// selected setup (or the one showing), from its group: 2D, 3D or drilling.
    fn add_menu(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = self.docs.get_mut(self.active) else {
            ui.label(widgets::hint_text("Open or start a job first."));
            return;
        };
        let id = doc.id;
        if ui.button("Model…").clicked() {
            self.dialog.open(FileRequest::AddModels(id, None));
            ui.close();
            return;
        }
        if ui.button("Box").clicked() {
            doc.add_box();
            ui.close();
        }
        // A stock of the layout in hand: a job with none has none to add to.
        let layout = doc.layout_in_hand();
        if ui
            .add_enabled(layout.is_some(), egui::Button::new("Stock"))
            .clicked()
            && let Some(l) = layout
        {
            doc.add_stock(&l);
            ui.close();
        }
        if ui.button("Setup").clicked() {
            doc.add_setup();
            ui.close();
        }
        let target = match &doc.selection {
            Selection::Setup(s) | Selection::Operation(s, _) => Some(s.clone()),
            _ => doc.active.clone(),
        };
        ui.separator();
        let menu = ui.add_enabled_ui(target.is_some(), |ui| {
            browser::operation_menus(ui, |strategy| {
                if let Some(setup) = &target {
                    doc.add_operation(setup, strategy);
                }
            });
        });
        match &target {
            Some(setup) => menu.response.on_hover_text(format!("to setup '{setup}'")),
            None => menu.response.on_disabled_hover_text("the job has no setup"),
        };
    }

    /// The line under the menu bar: the jobs' tabs, and at its right end the
    /// tool library, the machine library and Settings.
    pub(super) fn tabs(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut close = None;
        let mut chosen = None;
        let mut new = false;
        // The libraries and Settings at the right end, always in sight: the
        // jobs' tabs give way to them, scrolling where the row is too narrow.
        let tools = &mut self.tools.open;
        let machines = &mut self.machines.open;
        let settings = &mut self.settings_open;
        let docs = &self.docs;
        let active = self.active;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            window_button(ui, settings, "Settings", "Settings");
            window_button(ui, machines, "Machines", "Machine library");
            window_button(ui, tools, "Tools", "Tool library");
            ui.separator();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt("job-tabs")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            job_tabs(ui, docs, active, (&mut chosen, &mut close, &mut new));
                        });
                    });
            });
        });
        // Each once what is typed into a field of the job showing is taken.
        if let Some(id) = chosen {
            self.once_taken(&ctx, true, move |app, _| {
                if let Some(i) = app.docs.iter().position(|d| d.id == id) {
                    app.active = i;
                }
            });
        }
        if new {
            self.once_taken(&ctx, true, |app, _| app.new_job());
        }
        if let Some(id) = close {
            self.once_taken(&ctx, true, move |app, _| app.close(id));
        }
    }
}

/// The jobs' tabs, each with its ×, and + for a new job: which was chosen,
/// closed, and whether a new one was asked for.
fn job_tabs(
    ui: &mut egui::Ui,
    docs: &[Document],
    active: usize,
    (chosen, close, new): (&mut Option<DocId>, &mut Option<DocId>, &mut bool),
) {
    for (i, doc) in docs.iter().enumerate() {
        let mut title = doc.title();
        if doc.dirty() {
            title.push_str(" •");
        }
        let r = ui.selectable_label(i == active, title);
        let r = match &doc.path {
            Some(p) => r.on_hover_text(p.display().to_string()),
            None => r.on_hover_text("not saved yet"),
        };
        if r.clicked() && i != active {
            *chosen = Some(doc.id);
        }
        if widgets::icon_button(ui, widgets::Icon::X, "close this job").clicked() {
            *close = Some(doc.id);
        }
        ui.separator();
    }
    if widgets::icon_button(ui, widgets::Icon::Plus, "new job").clicked() {
        *new = true;
    }
}

/// A button that opens the window `name` while `open` is not, and closes it
/// while it is, lit while it is open.
fn window_button(ui: &mut egui::Ui, open: &mut bool, text: &str, name: &str) {
    let r = ui
        .add(egui::Button::selectable(*open, text))
        .on_hover_text(if *open {
            format!("{name}: click to close it")
        } else {
            name.to_string()
        });
    if r.clicked() {
        *open = !*open;
    }
}

impl App {
    /// With no job open: what can be done.
    pub(super) fn start_screen(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.25);
            // The wordmark: Fira Code at 500, as the design system sets it where a
            // logo would go.
            ui.label(
                egui::RichText::new("camcraft")
                    .family(egui::FontFamily::Name(theme::MONO_MEDIUM.into()))
                    .size(theme::TEXT_LG)
                    .color(theme::egui_color(theme::text_1())),
            );
            ui.add_space(theme::SPACE_4);
            if widgets::button(ui, Variant::Primary, Size::Md, Some(Icon::Plus), "New job")
                .clicked()
            {
                self.new_job();
            }
            ui.add_space(theme::SPACE_3);
            if widgets::button(ui, Variant::Secondary, Size::Md, None, "Open job…").clicked() {
                self.dialog.open(FileRequest::OpenJobs);
            }
            if !self.worker.idle() {
                ui.add_space(theme::SPACE_3);
                ui.spinner();
            }
            if !self.recent.is_empty() {
                ui.add_space(theme::SPACE_5);
                ui.label(widgets::section_label("Recent"));
                for path in self.recent.clone() {
                    let name = path.file_name().map_or_else(
                        || path.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    );
                    if ui
                        .link(name)
                        .on_hover_text(path.display().to_string())
                        .clicked()
                    {
                        self.open_job(&ctx, path);
                    }
                }
            }
            for (level, text) in &self.log {
                ui.colored_label(log_color(*level), text);
            }
        });
    }
}
