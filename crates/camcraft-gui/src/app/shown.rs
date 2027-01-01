//! What the view shows, in the app ([decision 0093]): the caption naming it,
//! a "go there" that selects where it goes, and which machine's run a setup
//! shows. What is shown is the document's ([`Document::select`]).
//!
//! [decision 0093]: ../../../../docs/decisions/0093-what-is-shown.md

use eframe::egui;
use glam::DVec3;

use super::App;
use crate::document::{Document, ProgramId, Selection, Showing};
use crate::playback::GoneTo;
use crate::playback::transport::RunOn;
use crate::worker::DocId;
use camcraft_ui::help::Help;
use camcraft_ui::help::topics::app as topics;
use camcraft_ui::theme;

/// Where a "go there" brings the view in on: `at`, `around` round it, once
/// setup `setup` of job `id` is what the view shows, with its own camera.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Focus {
    id: DocId,
    setup: String,
    at: DVec3,
    around: f32,
}

impl App {
    /// A "go there" in setup `setup` of job `id` went to `gone`, its playhead
    /// already there: the operation the move is in is selected, so the view
    /// shows the setup and the panel that operation, and the view is brought
    /// in on the move once it shows the setup, in the setup's own
    /// coordinates.
    pub(super) fn gone_to(&mut self, ctx: &egui::Context, id: DocId, setup: String, gone: GoneTo) {
        // Going there is to see it cut there.
        if let Some(doc) = self.find(id) {
            doc.simulate(true);
        }
        self.focus = Some(Focus {
            id,
            setup: setup.clone(),
            at: gone.at,
            around: gone.around,
        });
        self.once_taken(ctx, true, move |app, _| {
            if let Some(doc) = app.find(id) {
                doc.select(Selection::Operation(setup, gone.op));
            }
        });
        ctx.request_repaint();
    }

    /// Show the G-code of `program` of job `id` in the dock: the program
    /// selected, so the view shows its setup, run on its machine and
    /// simulated, and the dock opened on its *G-code* tab.
    pub(super) fn show_gcode(&mut self, ctx: &egui::Context, id: DocId, program: ProgramId) {
        self.once_taken(ctx, false, move |app, ctx| {
            let Some(doc) = app.find(id) else {
                return;
            };
            let (machine, setup) = program;
            doc.run_on(&setup, &machine);
            doc.select(Selection::Program(machine, setup));
            doc.simulate(true);
            crate::dock::set_tab(ctx, crate::dock::GCODE);
            crate::dock::set_opened(ctx, true);
            ctx.request_repaint();
        });
    }

    /// Bring the view in where a "go there" asked, once it shows the setup
    /// it went to; asked each frame after the camera is the shown thing's.
    pub(super) fn bring_focus(&mut self, ctx: &egui::Context) {
        let Some(f) = &self.focus else {
            return;
        };
        if self.shown == Some((f.id, Showing::Setup(f.setup.clone()))) {
            self.viewport.focus(f.at, f.around);
            self.focus = None;
            ctx.request_repaint();
        } else if self.docs.iter().all(|d| d.id != f.id) {
            self.focus = None;
        }
    }

    /// The caption in the view's top left corner, in `rect`: what the view
    /// shows, named; a click selects it again. Whether the pointer was on it,
    /// so a click there picks nothing in the view, and where it is, for the
    /// Display panel's button to stand under it.
    pub(super) fn caption(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
    ) -> (bool, Option<egui::Rect>) {
        let Some((text, selection)) = self.doc().and_then(Document::shown_caption) else {
            return (false, None);
        };
        let at = rect.min + egui::vec2(theme::SPACE_3, theme::SPACE_3);
        let response = egui::Area::new(egui::Id::new("view-caption"))
            .order(egui::Order::Middle)
            .fixed_pos(at)
            .constrain_to(rect)
            .show(ui.ctx(), |ui| {
                ui.add(
                    egui::Button::new(
                        egui::RichText::new(text)
                            .size(theme::TEXT_SM)
                            .color(theme::egui_color(theme::text_2())),
                    )
                    .fill(theme::egui_color(theme::surface_1()).gamma_multiply(0.85))
                    .stroke(egui::Stroke::new(1.0, theme::egui_color(theme::border())))
                    .corner_radius(2.0)
                    // One line: the area is as narrow as what it held last,
                    // so a name wrapped there would stay wrapped.
                    .wrap_mode(egui::TextWrapMode::Extend),
                )
                .help(&topics::CAPTION)
            })
            .inner;
        if response.clicked()
            && let Some(doc) = self.docs.get_mut(self.active)
        {
            doc.select(selection);
        }
        (
            response.hovered() || response.clicked(),
            Some(response.rect),
        )
    }

    /// The machines the setup the view shows is written for, and the one
    /// its run is shown for, where there is more than one.
    pub(super) fn run_on_choice(&self) -> Option<RunOn> {
        let doc = self.doc()?;
        let setup = doc.shown_setup()?;
        let index = doc.setup_index(setup)?;
        let machines: Vec<String> = doc
            .job
            .machines_of(index)
            .into_iter()
            .flatten()
            .map(str::to_string)
            .collect();
        (machines.len() > 1).then(|| RunOn {
            chosen: doc.shown_machine(index).unwrap_or_default().to_string(),
            machines,
        })
    }

    /// Show the setup the view shows as run on `machine`.
    pub(super) fn choose_run_on(&mut self, machine: &str) {
        if let Some(doc) = self.docs.get_mut(self.active)
            && let Some(setup) = doc.shown_setup().map(str::to_string)
        {
            doc.run_on(&setup, machine);
        }
    }
}

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
