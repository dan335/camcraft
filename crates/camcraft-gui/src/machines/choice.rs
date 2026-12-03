//! Choosing an NC program's machine: one the job already has, or one of the
//! person's machine library or the System machines, put into the job when
//! chosen, whose copy then follows it, as a tool's does ([decision 0077]).
//!
//! [decision 0077]: ../../../../docs/decisions/0077-jobs-follow-their-libraries.md

use camcraft_session::library::follow::Libraries;
use eframe::egui;

use super::Which;
use crate::ui::theme;
use crate::ui::widgets;

/// What was chosen for an NC program's machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MachineChoice {
    /// None: the NC program says nothing of its machine.
    NotSaid,
    /// One of the job's own machines, by name.
    Job(String),
    /// A machine of the library or the System ones, to put into the job.
    Library(Which),
}

/// The NC program's machine, `current`, in a list that drops to offer every
/// other, under a heading for where it comes from: the job's own, named in
/// `job`, then the person's machines and the System ones of `offered`. What
/// was chosen, if anything.
pub fn machine_select(
    ui: &mut egui::Ui,
    current: Option<&str>,
    job: &[String],
    offered: &Libraries<'_>,
) -> Option<MachineChoice> {
    let mut chosen = None;
    egui::ComboBox::from_id_salt("machine")
        .selected_text(current.unwrap_or("Not said"))
        .width(220.0)
        // Tall enough for every heading and machine: a person has few.
        .height(480.0)
        .show_ui(ui, |ui| {
            ui.set_min_width(240.0);
            if ui.selectable_label(current.is_none(), "Not said").clicked() {
                chosen = Some(MachineChoice::NotSaid);
            }
            if !job.is_empty() {
                heading(ui, "In this job");
                for name in job {
                    if ui
                        .selectable_label(current == Some(name.as_str()), name)
                        .clicked()
                    {
                        chosen = Some(MachineChoice::Job(name.clone()));
                    }
                }
            }
            heading(ui, "My machines");
            match offered.machines {
                None => {
                    ui.label(widgets::hint_text("The machine library could not be read."));
                }
                Some(mine) if mine.is_empty() => {
                    ui.label(widgets::hint_text(
                        "None yet: add them in the machine library.",
                    ));
                }
                Some(mine) => {
                    for name in mine.keys() {
                        if ui.selectable_label(false, name).clicked() {
                            chosen = Some(MachineChoice::Library(Which::Mine(name.clone())));
                        }
                    }
                }
            }
            heading(ui, "System");
            for (name, _) in offered.system_machines {
                if ui.selectable_label(false, *name).clicked() {
                    chosen = Some(MachineChoice::Library(Which::System((*name).to_string())));
                }
            }
        });
    chosen
}

/// A heading over a group of the machines offered.
fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(theme::SPACE_3);
    ui.label(widgets::section_label(text));
    ui.add_space(theme::SPACE_1);
}
