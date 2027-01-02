//! Saving jobs, and leaving with everything saved: a job saved where it was
//! or somewhere else, a save that failed said over the job until it is
//! answered, and what is asked before the app closes.

use std::path::PathBuf;

use eframe::egui;

use super::prompts::{Answer, Prompt, answer};
use super::{App, explain};
use crate::document::{Document, Level};
use crate::file_dialog::FileRequest;
use crate::worker::DocId;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Variant};

/// A save that failed.
#[derive(Debug)]
pub(super) struct NotSaved {
    doc: DocId,
    /// Where it was to be saved.
    path: PathBuf,
    /// Why it was not, in words to show.
    why: String,
    /// Whether the same may work if tried again.
    retry: bool,
}

impl App {
    /// Save job `id` to `path`, or where it was when `path` is `None`, asking where
    /// if it has never been saved. Not over a job open in another tab, which
    /// would write over it in turn. One that could not be saved is asked about
    /// ([`App::not_saved_prompt`]).
    pub(super) fn save_job(&mut self, id: DocId, path: Option<PathBuf>) {
        let Some(doc) = self.find(id) else {
            return;
        };
        let Some(path) = path.or_else(|| doc.path.clone()) else {
            self.save_as(id);
            return;
        };
        let elsewhere = self.tab_of(&path).and_then(|i| self.docs.get(i));
        if elsewhere.is_some_and(|d| d.id != id) {
            let why = "That file is open in another tab. Close that tab first, or save this job \
                       under another name."
                .to_string();
            self.could_not_save((id, path), why, false);
            return;
        }
        let Some(doc) = self.find(id) else {
            return;
        };
        match doc.save_to(&path) {
            Ok(()) => {
                let saved = doc.path.clone().unwrap_or(path);
                doc.note(Level::Info, format!("saved {}", saved.display()));
                self.remember(&saved);
                if self.close_after_save == Some(id) {
                    self.close_after_save = None;
                    self.remove(id);
                }
            }
            Err(e) => self.could_not_save((id, path), explain(&e), true),
        }
    }

    /// Job `id` was not saved at `path`, for `why`: in its log, and asked
    /// about.
    fn could_not_save(&mut self, (id, path): (DocId, PathBuf), why: String, retry: bool) {
        if let Some(doc) = self.find(id) {
            doc.note(Level::Error, format!("not saved: {why}"));
        }
        self.not_saved.push_back(NotSaved {
            doc: id,
            path,
            why,
            retry,
        });
    }

    /// Ask where to save job `id`: the dialog starts at its own file, or with
    /// its title in the folder jobs were last in ([`super::dialog_about`]).
    pub(super) fn save_as(&mut self, id: DocId) {
        self.dialog.open(FileRequest::SaveJob(id));
    }

    /// The save that failed first of those not answered yet, those of jobs
    /// closed since let go of.
    pub(super) fn save_failed(&mut self) -> Option<&NotSaved> {
        let docs = &self.docs;
        self.not_saved
            .retain(|n| docs.iter().any(|d| d.id == n.doc));
        self.not_saved.front()
    }

    /// A job that could not be saved: why, and that it is still open with its
    /// changes, to try again or save it somewhere else.
    pub(super) fn not_saved_prompt(
        &self,
        ui: &mut egui::Ui,
        then: &mut Option<Answer>,
        done: &mut bool,
    ) {
        let failed = self.not_saved.front();
        let Some((n, doc)) =
            failed.and_then(|n| Some((n, self.docs.iter().find(|d| d.id == n.doc)?)))
        else {
            *done = true;
            return;
        };
        let id = n.doc;
        widgets::dialog(
            ui,
            &format!("{} was not saved", doc.title()),
            |ui| {
                ui.label(n.path.display().to_string());
                ui.add_space(theme::SPACE_3);
                ui.label(&n.why);
                ui.add_space(theme::SPACE_3);
                ui.label("The job is still open, with its changes.");
            },
            |ui| {
                if n.retry && answer(ui, Variant::Primary, "Try again").clicked() {
                    let path = n.path.clone();
                    *then = Some(Box::new(move |app: &mut Self| {
                        app.not_saved.pop_front();
                        app.save_job(id, Some(path));
                    }));
                }
                if answer(ui, Variant::Secondary, "Save As…").clicked() {
                    *then = Some(Box::new(move |app: &mut Self| {
                        app.not_saved.pop_front();
                        app.save_as(id);
                    }));
                }
                if answer(ui, Variant::Ghost, "Close").clicked() {
                    *done = true;
                }
            },
        );
    }

    // ---- leaving ----------------------------------------------------------------

    /// Save what the libraries hold unsaved, tried again where it failed.
    pub(super) fn save_libraries(&mut self) {
        // One that is not saved still says why ([`App::unsaved_libraries`]).
        let _ = self.tools.save_before_leaving();
        let _ = self.machines.save_before_leaving();
    }

    /// Each library with changes that are not saved, as a person knows it,
    /// and why not.
    fn unsaved_libraries(&self) -> impl Iterator<Item = (&'static str, &str)> {
        [
            ("The tool library", self.tools.unsaved()),
            ("The machine library", self.machines.unsaved()),
        ]
        .into_iter()
        .filter_map(|(what, why)| Some((what, why?)))
    }

    /// Whether closing the app would lose anything.
    pub(super) fn unsaved(&self) -> bool {
        self.docs.iter().any(Document::dirty) || self.unsaved_libraries().next().is_some()
    }

    /// Save everything, then close the app if nothing is left unsaved: a job
    /// that could not be saved is asked about, and a library that could not
    /// is asked about here again.
    fn save_all_and_quit(&mut self) {
        let unsaved = self.docs.iter().filter(|d| d.dirty());
        let ids: Vec<DocId> = unsaved.map(|d| d.id).collect();
        for id in ids {
            self.save_job(id, None);
        }
        self.save_libraries();
        if !self.unsaved() {
            self.quitting = true;
        } else if self.not_saved.is_empty() {
            self.prompt = Some(Prompt::Quit);
        }
    }

    /// Quit with unsaved changes: save them all first, or not.
    pub(super) fn quit_prompt(
        &self,
        ui: &mut egui::Ui,
        then: &mut Option<Answer>,
        done: &mut bool,
    ) {
        let unsaved: Vec<&Document> = self.docs.iter().filter(|d| d.dirty()).collect();
        let all_have_a_place = unsaved.iter().all(|d| d.path.is_some());
        widgets::dialog(
            ui,
            "Quit with unsaved changes?",
            |ui| {
                for d in &unsaved {
                    ui.label(format!("• {}", d.title()));
                }
                for (what, why) in self.unsaved_libraries() {
                    ui.label(format!("• {what} could not be saved: {why}"));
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
                    *then = Some(Box::new(Self::save_all_and_quit));
                }
                if answer(ui, Variant::Danger, "Quit without saving").clicked() {
                    *then = Some(Box::new(|app: &mut Self| app.quitting = true));
                }
                if answer(ui, Variant::Ghost, "Cancel").clicked() {
                    *done = true;
                }
            },
        );
    }
}
