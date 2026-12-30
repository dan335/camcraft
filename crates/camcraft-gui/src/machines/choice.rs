//! Choosing a job's machine: one of the person's machine library, or a new one,
//! put into the job when chosen, whose copy then follows it, as a tool's does
//! ([decision 0077]).
//!
//! [decision 0077]: ../../../../docs/decisions/0077-jobs-follow-their-libraries.md

use camcraft_job::Job;
use camcraft_session::library::follow::Libraries;
use eframe::egui;

use camcraft_ui::widgets;

/// What a job with no machine asks for, in the tree and on the panel.
pub const CHOOSE_A_MACHINE: &str = "Choose a machine…";

/// What makes a machine, in the lists machines are chosen from.
const NEW_MACHINE: &str = "New machine…";

/// The machine chosen for a job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MachineChoice {
    /// One of the machine library, by name.
    Library(String),
    /// One not made yet: made in the machine library, then used.
    New,
}

/// The items of a menu that chooses a machine for `job`: each of the library's
/// `offered`, one the job has already greyed, and a new one. What was chosen,
/// if anything.
pub fn machine_items(
    ui: &mut egui::Ui,
    job: &Job,
    offered: &Libraries<'_>,
) -> Option<MachineChoice> {
    let Some(mine) = offered.machines else {
        ui.label(widgets::hint_text("The machine library could not be read."));
        return None;
    };
    let mut chosen = None;
    for (name, machine) in mine {
        let has = machine.id.is_some() && job.specs().any(|m| m.id == machine.id);
        let r = ui
            .add_enabled(!has, egui::Button::new(name))
            .on_disabled_hover_text("This job has this machine already.");
        if r.clicked() {
            chosen = Some(MachineChoice::Library(name.clone()));
            ui.close();
        }
    }
    if !mine.is_empty() {
        ui.separator();
    }
    if ui.button(NEW_MACHINE).clicked() {
        chosen = Some(MachineChoice::New);
        ui.close();
    }
    chosen
}
