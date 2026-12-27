//! The question asked when a STEP file added holds several bodies, the parts
//! of a thing drawn together: one model, or a model for each part. One
//! question for each such file, in turn; a file of one body is added without
//! one.

use std::path::{Path, PathBuf};

use camcraft_session::StepBody;
use eframe::egui;

use super::App;
use super::prompts::Answer;
use crate::document::{Level, ModelsFor};
use crate::properties::size_text;
use crate::worker::{DocId, Request, Task};
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Size, Variant};

/// Whether `path` names a STEP file, which may hold several bodies.
pub(super) fn is_step(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("step") || e.eq_ignore_ascii_case("stp"))
}

/// A STEP file of several bodies chosen to add, waiting on its question.
#[derive(Debug, Clone)]
pub(crate) struct Asked {
    /// The job it is added to.
    pub doc: DocId,
    /// The file.
    pub path: PathBuf,
    /// What it is added for: the job, a setup's models or its fixtures.
    pub into: ModelsFor,
    /// Its bodies, in order.
    pub bodies: Vec<StepBody>,
}

/// How a file of several bodies is added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Choice {
    /// As one model, the whole file.
    Whole,
    /// As a model for each body.
    Parts,
    /// Not at all.
    Cancel,
}

/// The question about the file at `path`, of `bodies`, which would be added
/// as models `names`, one for each: the answer, once one is given.
pub(crate) fn question(
    ui: &mut egui::Ui,
    m: Measure,
    path: &Path,
    bodies: &[StepBody],
    names: &[String],
) -> Option<Choice> {
    let file = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    widgets::dialog(
        ui,
        &format!("{file} holds {} parts", bodies.len()),
        |ui| {
            ui.label(
                "Add it as one model, or as a model for each part. Each part stays where the file \
                 puts it, and you can turn and arrange each one by itself.",
            );
            ui.add_space(theme::SPACE_2);
            egui::ScrollArea::vertical()
                .id_salt("parts")
                .max_height(240.0)
                .show(ui, |ui| {
                    egui::Grid::new("parts")
                        .num_columns(3)
                        .spacing([theme::SPACE_4, theme::ROW_GAP])
                        .show(ui, |ui| {
                            for (k, (b, name)) in bodies.iter().zip(names).enumerate() {
                                ui.label(widgets::hint_text(format!("{}", k + 1)));
                                ui.label(name);
                                ui.label(
                                    widgets::mono(size_text(m, b.max - b.min, 1), theme::TEXT_SM)
                                        .color(theme::egui_color(theme::text_2())),
                                );
                                ui.end_row();
                            }
                        });
                });
        },
        |ui| {
            let mut chosen = None;
            let button = |ui: &mut egui::Ui, variant, label| {
                widgets::button(ui, variant, Size::Md, None, label)
            };
            if button(ui, Variant::Primary, "A model for each part").clicked() {
                chosen = Some(Choice::Parts);
            }
            if button(ui, Variant::Secondary, "One model").clicked() {
                chosen = Some(Choice::Whole);
            }
            if button(ui, Variant::Ghost, "Cancel").clicked() {
                chosen = Some(Choice::Cancel);
            }
            chosen
        },
    )
}

/// What the log says of models `names` added for `into`.
fn added_said(names: &[String], into: &ModelsFor) -> String {
    let names = names.join(", ");
    match into {
        ModelsFor::Fixtures(setup) => format!("added {names}, each a fixture of setup '{setup}'"),
        ModelsFor::Job | ModelsFor::Setup(_) => format!("added {names}"),
    }
}

impl App {
    /// Add model files `paths` to job `id` for `into`: the job, a setup's
    /// models or its fixtures ([`ModelsFor`]). A STEP file may hold several
    /// parts: its bodies are listed first, by the worker, to ask how to add
    /// it, what it is for carried with it; any other file is one model, added
    /// at once.
    pub(super) fn add_model_files(
        &mut self,
        ctx: &egui::Context,
        id: DocId,
        paths: Vec<PathBuf>,
        into: ModelsFor,
    ) {
        let (step, others): (Vec<PathBuf>, Vec<PathBuf>) =
            paths.into_iter().partition(|p| is_step(p));
        for path in step {
            let task = Task::Bodies {
                path: path.clone(),
                into: into.clone(),
            };
            self.worker.start(ctx, id, task, Request::Bodies { path });
        }
        if !others.is_empty()
            && let Some(doc) = self.find(id)
        {
            let names = doc.add_models_for(&others, &into);
            doc.note(Level::Info, added_said(&names, &into));
        }
    }

    /// Add model files `paths` to the showing job, as choosing them in the
    /// file dialog does. Only the snapshot harness asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn add_models_for_snapshot(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        if let Some(id) = self.docs.get(self.active).map(|d| d.id) {
            self.add_model_files(ctx, id, paths, ModelsFor::Job);
        }
    }

    /// Turn a face of model `model`'s part in the first layout that has it
    /// up, or down where `down`, as clicking it in the view after Face up…
    /// or Face down… does: its largest flat face
    /// that does not already face that way. Whether it turned. Only the
    /// snapshot harness asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn face_up_for_snapshot(&mut self, model: &str, down: bool) -> bool {
        use crate::picking::slots::Slot;
        use camcraft_geom::topology::FaceKind;
        let Some(doc) = self.docs.get_mut(self.active) else {
            return false;
        };
        let Some((layout, index)) = doc
            .job
            .layouts
            .iter()
            .find_map(|l| Some((l.name.clone(), l.parts_of(model).next()?.0)))
        else {
            return false;
        };
        let Some((loaded, _)) = doc.part_loaded(&layout, index) else {
            return false;
        };
        let face = loaded
            .body
            .topology()
            .faces()
            .iter()
            .enumerate()
            .filter(
                |(_, f)| matches!(f.kind, FaceKind::Plane { normal, .. } if normal.z.abs() < 0.5),
            )
            .max_by(|(_, a), (_, b)| a.area.total_cmp(&b.area))
            .and_then(|(k, _)| u32::try_from(k).ok());
        let Some(face) = face else {
            return false;
        };
        // Chosen, the part's layout is shown alone, and the click is on it.
        doc.select(crate::document::Selection::Part(layout.clone(), index));
        doc.refresh_alone();
        let id = doc.id;
        let m = self.measure();
        self.picking.refresh(self.docs.get(self.active), m);
        let Some(doc) = self.docs.get_mut(self.active) else {
            return false;
        };
        self.picking.arm(
            id,
            Slot::FaceUp {
                layout,
                index,
                model: model.to_string(),
                down,
            },
        );
        self.picking.click_face_for_snapshot(doc, model, face)
    }

    /// The first file waiting on its question, asked: what answering does,
    /// once one is given. `done` where there is nothing to ask, or it was
    /// cancelled.
    pub(super) fn parts_prompt(
        &self,
        ui: &mut egui::Ui,
        then: &mut Option<Answer>,
        done: &mut bool,
    ) {
        let Some(asked) = self.asked.front() else {
            *done = true;
            return;
        };
        let Some(doc) = self.docs.iter().find(|d| d.id == asked.doc) else {
            *done = true;
            return;
        };
        let names = doc.part_names(&asked.path, &asked.bodies);
        let m = self.measure();
        match question(ui, m, &asked.path, &asked.bodies, &names) {
            Some(Choice::Cancel) => *done = true,
            Some(choice) => {
                *then = Some(Box::new(move |app: &mut Self| {
                    if let Some(asked) = app.asked.pop_front() {
                        app.add_asked(&asked, choice);
                    }
                }));
            }
            None => {}
        }
    }

    /// Add file `asked` to its job as chosen, for what it was added for, and
    /// say so.
    pub(super) fn add_asked(&mut self, asked: &Asked, choice: Choice) {
        let Some(doc) = self.find(asked.doc) else {
            return;
        };
        let names = match choice {
            Choice::Whole => doc.add_models_for(std::slice::from_ref(&asked.path), &asked.into),
            Choice::Parts => doc.add_parts_for(&asked.path, &asked.bodies, &asked.into),
            Choice::Cancel => return,
        };
        doc.note(Level::Info, added_said(&names, &asked.into));
    }

    /// The first file waiting on its question, not added: its question was
    /// cancelled.
    pub(super) fn parts_cancelled(&mut self) {
        if let Some(asked) = self.asked.pop_front()
            && let Some(doc) = self.find(asked.doc)
        {
            doc.note(
                Level::Info,
                format!("{} was not added", asked.path.display()),
            );
        }
    }
}

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
