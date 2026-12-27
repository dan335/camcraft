//! The questions the app stops to ask: close or quit with unsaved changes, find
//! models that are missing, post programs although something stands in the
//! way, save a job over a file the file dialog did not ask about, and add a
//! STEP file of several parts as one model or a model for each (`parts`), and
//! a job that could not be opened while others are open (`opening`). Each is
//! the design system's Dialog: a title, what it is about, and the answers on
//! the right, the one that cannot be undone in red.

use std::path::Path;

use eframe::egui;

use super::App;
use crate::document::Document;
use crate::file_dialog::FileRequest;
use crate::worker::DocId;
use camcraft_ui::field::choice;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Size, Variant};

/// What answering a prompt does, once the prompt is drawn.
pub(super) type Answer = Box<dyn FnOnce(&mut App)>;

/// A question the app is waiting on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Prompt {
    /// Close job `doc`, which has unsaved changes?
    Close(DocId),
    /// Quit, with unsaved changes in some jobs?
    Quit,
    /// Job `doc` names models that are not where it says.
    Missing(DocId),
    /// Post the planned programs? Something stands in the way: see `post_plan`.
    Post,
    /// Save a job over a file the file dialog did not ask about? See `replace`.
    Replace,
    /// Add a STEP file of several parts as one model, or a model for each?
    /// See `asked`.
    Parts,
    /// A job could not be opened while others are open, where the start
    /// screen is not there to say so: see `opening`.
    Opening,
    /// Write a program that resumes a setup partway? See `resume_plan`.
    Resume,
}

/// A dialog's button, at the size its footer has them.
pub(super) fn answer(ui: &mut egui::Ui, variant: Variant, label: &str) -> egui::Response {
    widgets::button(ui, variant, Size::Md, None, label)
}

impl App {
    /// The prompt waiting, if one is, over everything: what answering it does is
    /// done once it is drawn. Programs rendered, or a file to save over, while
    /// another question waited are asked about once it is answered.
    pub(super) fn prompts(&mut self, ctx: &egui::Context) {
        if self.prompt.is_none() {
            if self.post_plan.is_some() {
                self.prompt = Some(Prompt::Post);
            } else if self.replace.is_some() {
                self.prompt = Some(Prompt::Replace);
            } else if !self.asked.is_empty() {
                self.prompt = Some(Prompt::Parts);
            } else if self.opening.is_some() && !self.docs.is_empty() {
                self.prompt = Some(Prompt::Opening);
            } else if self.resume_plan.is_some() {
                self.prompt = Some(Prompt::Resume);
            }
        }
        let Some(prompt) = self.prompt.clone() else {
            return;
        };
        let mut done = false;
        let mut then: Option<Answer> = None;
        let modal = egui::Modal::new(egui::Id::new("prompt")).show(ctx, |ui| {
            ui.set_width(420.0);
            match &prompt {
                Prompt::Close(id) => self.close_prompt(ui, *id, &mut then, &mut done),
                Prompt::Quit => self.quit_prompt(ui, &mut then, &mut done),
                Prompt::Missing(id) => self.missing_prompt(ui, *id, &mut then, &mut done),
                Prompt::Post => self.post_prompt(ui, ctx, &mut then, &mut done),
                Prompt::Replace => self.replace_prompt(ui, &mut then, &mut done),
                Prompt::Parts => self.parts_prompt(ui, &mut then, &mut done),
                Prompt::Opening => self.opening_prompt(ui, ctx, &mut then, &mut done),
                Prompt::Resume => self.resume_prompt(ui, ctx, &mut then, &mut done),
            }
        });
        if let Some(f) = then {
            self.prompt = None;
            f(self);
            if prompt == Prompt::Quit && self.docs.is_empty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        } else if done || modal.should_close() {
            self.prompt = None;
            match prompt {
                Prompt::Post => {
                    if let Some((id, names, _)) = self.post_plan.take() {
                        self.post_dropped(id, &names);
                    }
                }
                Prompt::Replace => self.replace = None,
                Prompt::Parts => self.parts_cancelled(),
                Prompt::Opening => self.opening = None,
                Prompt::Resume => self.resume_plan = None,
                Prompt::Close(_) | Prompt::Quit | Prompt::Missing(_) => {}
            }
        }
    }

    /// A job that could not be opened, said as the start screen says it
    /// ([`super::opening`]): try again where that may work, or close.
    fn opening_prompt(
        &self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        then: &mut Option<Answer>,
        done: &mut bool,
    ) {
        let Some(failed) = &self.opening else {
            *done = true;
            return;
        };
        widgets::dialog(
            ui,
            &failed.heading(),
            |ui| {
                ui.scope(|ui| {
                    super::opening::as_alert(ui, &super::opening::alert_label(failed));
                    super::opening::body(ui, failed);
                });
            },
            |ui| {
                if failed.retry && answer(ui, Variant::Primary, "Try again").clicked() {
                    let ctx = ctx.clone();
                    *then = Some(Box::new(move |app: &mut Self| {
                        app.answer_failure(&ctx, super::opening::Asked::TryAgain);
                    }));
                }
                if answer(ui, Variant::Ghost, "Close").clicked() {
                    *done = true;
                }
            },
        );
    }

    /// Save a job at a name the app completed with `.camcraft`, over a file
    /// already there that the file dialog never asked about: replace it, or
    /// not save.
    fn replace_prompt(&self, ui: &mut egui::Ui, then: &mut Option<Answer>, done: &mut bool) {
        let Some((_, path)) = &self.replace else {
            *done = true;
            return;
        };
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let folder = path.parent().map_or(Path::new(""), |p| p).display();
        widgets::dialog(
            ui,
            &format!("Replace {name}?"),
            |ui| {
                ui.label(format!(
                    "{folder} already has a file of that name. The name given had no \
                     .camcraft, so it was added, and the file dialog did not ask \
                     about this file. Replacing it loses what it holds."
                ));
            },
            |ui| {
                if answer(ui, Variant::Danger, "Replace").clicked() {
                    *then = Some(Box::new(|app: &mut Self| {
                        if let Some((id, path)) = app.replace.take() {
                            app.save_job(id, Some(path));
                        }
                    }));
                }
                if answer(ui, Variant::Ghost, "Cancel").clicked() {
                    *done = true;
                }
            },
        );
    }

    /// Close a job with unsaved changes: save it first, or not.
    fn close_prompt(
        &self,
        ui: &mut egui::Ui,
        id: DocId,
        then: &mut Option<Answer>,
        done: &mut bool,
    ) {
        let title = self
            .docs
            .iter()
            .find(|d| d.id == id)
            .map(Document::title)
            .unwrap_or_default();
        widgets::dialog(
            ui,
            &format!("Save changes to {title}?"),
            |ui| {
                ui.label("They are lost if you close without saving.");
                if self
                    .docs
                    .iter()
                    .any(|d| d.id == id && d.posted_since_saved())
                {
                    ui.label(
                        "This job has posted programs since it was last saved. If you \
                         close without saving, the job will not know them as its own, and \
                         will show them as changed on disk.",
                    );
                }
            },
            |ui| {
                if answer(ui, Variant::Primary, "Save").clicked() {
                    *then = Some(Box::new(move |app: &mut Self| {
                        app.close_after_save = Some(id);
                        app.save_job(id, None);
                    }));
                }
                if answer(ui, Variant::Danger, "Don't save").clicked() {
                    *then = Some(Box::new(move |app: &mut Self| app.remove(id)));
                }
                if answer(ui, Variant::Ghost, "Cancel").clicked() {
                    *done = true;
                }
            },
        );
    }

    /// Quit with unsaved changes: save them all first, or not.
    fn quit_prompt(&self, ui: &mut egui::Ui, then: &mut Option<Answer>, done: &mut bool) {
        let unsaved: Vec<&Document> = self.docs.iter().filter(|d| d.dirty()).collect();
        let all_have_a_place = unsaved.iter().all(|d| d.path.is_some());
        widgets::dialog(
            ui,
            "Quit with unsaved changes?",
            |ui| {
                for d in &unsaved {
                    ui.label(format!("• {}", d.title()));
                }
            },
            |ui| {
                let save = ui
                    .add_enabled_ui(all_have_a_place, |ui| {
                        answer(ui, Variant::Primary, "Save all and quit")
                    })
                    .inner
                    .on_disabled_hover_text(
                        "a new job needs a place first, so save it with Save As",
                    );
                if save.clicked() {
                    *then = Some(Box::new(|app: &mut Self| {
                        let ids: Vec<DocId> = app
                            .docs
                            .iter()
                            .filter(|d| d.dirty())
                            .map(|d| d.id)
                            .collect();
                        for id in ids {
                            app.save_job(id, None);
                        }
                        if app.docs.iter().all(|d| !d.dirty()) {
                            app.docs.clear();
                        }
                    }));
                }
                if answer(ui, Variant::Danger, "Quit without saving").clicked() {
                    *then = Some(Box::new(|app: &mut Self| app.docs.clear()));
                }
                if answer(ui, Variant::Ghost, "Cancel").clicked() {
                    *done = true;
                }
            },
        );
    }

    /// A job's models that are not where it says: find each, or leave it for now.
    fn missing_prompt(
        &self,
        ui: &mut egui::Ui,
        id: DocId,
        then: &mut Option<Answer>,
        done: &mut bool,
    ) {
        let (title, missing) = self
            .docs
            .iter()
            .find(|d| d.id == id)
            .map(|d| (d.title(), d.missing_models()))
            .unwrap_or_default();
        widgets::dialog(
            ui,
            &format!("{title}: models not found"),
            |ui| {
                ui.label("These files are not where the job expects them. Find each one, or leave it for now.");
                for name in missing {
                    ui.horizontal(|ui| {
                        ui.label(&name);
                        if widgets::button(ui, Variant::Secondary, Size::Sm, None, "Find…")
                            .clicked()
                        {
                            *then = Some(Box::new(move |app: &mut Self| {
                                app.dialog.open(FileRequest::Locate(id, name));
                            }));
                        }
                    });
                }
            },
            |ui| {
                if answer(ui, Variant::Ghost, "Later").clicked() {
                    *done = true;
                }
            },
        );
    }

    /// Post NC programs although setups among them did not pass their
    /// checks, or files where their programs go are not the job's own: each
    /// such file named, with what it is, to replace or not.
    fn post_prompt(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        then: &mut Option<Answer>,
        done: &mut bool,
    ) {
        let Some((id, names, plan)) = self.post_plan.as_ref() else {
            *done = true;
            return;
        };
        let title = format!(
            "Post {} program(s) of NC program {}?",
            plan.programs.len(),
            names
                .iter()
                .map(|n| format!("'{n}'"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let go = if plan.refused.is_empty() {
            "Replace and post"
        } else {
            "Post anyway"
        };
        let id = *id;
        // Ticked in the body, read in the footer.
        let anyway = std::cell::Cell::new(self.post_anyway);
        widgets::dialog(
            ui,
            &title,
            |ui| {
                if !plan.refused.is_empty() {
                    ui.label(widgets::error_text(
                        "These setups did NOT pass their checks. Their programs are \
                         not safe to run as they stand:",
                    ));
                    egui::ScrollArea::vertical()
                        .id_salt("refused")
                        .max_height(180.0)
                        .show(ui, |ui| {
                            for (setup, why) in &plan.refused {
                                ui.strong(setup);
                                for w in why {
                                    ui.label(format!("• {w}"));
                                }
                            }
                        });
                    let mut ticked = anyway.get();
                    choice::toggle(
                        ui,
                        &mut ticked,
                        "I know why, and I want these programs anyway",
                    );
                    anyway.set(ticked);
                }
                if !plan.in_the_way.is_empty() {
                    if !plan.refused.is_empty() {
                        ui.add_space(theme::SPACE_3);
                    }
                    ui.label(match plan.in_the_way.len() {
                        1 => "Posting will replace a file that this job did not write:",
                        _ => "Posting will replace files that this job did not write:",
                    });
                    egui::ScrollArea::vertical()
                        .id_salt("in the way")
                        .max_height(180.0)
                        .show(ui, |ui| {
                            for file in &plan.in_the_way {
                                ui.strong(file.path.display().to_string());
                                ui.label(format!("{}.", file.what.said()));
                            }
                        });
                    ui.label(
                        "To keep a file, cancel and give the NC program another folder or \
                         file name.",
                    );
                }
            },
            |ui| {
                let allowed = plan.refused.is_empty() || anyway.get();
                let go = ui
                    .add_enabled_ui(allowed, |ui| answer(ui, Variant::Danger, go))
                    .inner;
                if go.clicked() {
                    let ctx = ctx.clone();
                    *then = Some(Box::new(move |app: &mut Self| {
                        if let Some((_, names, plan)) = app.post_plan.take() {
                            app.write_post(&ctx, id, (names, false), plan, true);
                        }
                    }));
                }
                if answer(ui, Variant::Ghost, "Cancel").clicked() {
                    *done = true;
                }
            },
        );
        self.post_anyway = anyway.get();
    }
}
