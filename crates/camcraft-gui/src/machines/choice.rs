//! Choosing a setup's machine: one the job already has, or one of the
//! person's machine library or the System machines, copied into the job when
//! chosen, never linked, as a tool is.

use std::collections::BTreeMap;

use camcraft_core::job::Machine;
use eframe::egui;

use crate::ui::theme;
use crate::ui::widgets;

/// What was chosen for a setup's machine.
#[derive(Debug, Clone, PartialEq)]
pub enum MachineChoice {
    /// None: the setup says nothing of its machine.
    NotSaid,
    /// One of the job's own machines, by name.
    Job(String),
    /// A machine of the library or the System ones, to copy into the job: its
    /// name there, and what it is.
    Copy(String, Box<Machine>),
}

/// The machines a job's are chosen from besides its own: the person's library,
/// and the System machines, in their order.
#[derive(Clone, Copy)]
pub struct Libraries<'a> {
    /// The person's machine library.
    pub library: &'a BTreeMap<String, Machine>,
    /// The System machines.
    pub system: &'a [(&'static str, Machine)],
}

/// The setup's machine, `current`, in a list that drops to offer every other,
/// under a heading for where it comes from: the job's own, named in `job`,
/// then those of `offered`. What was chosen, if anything.
pub fn machine_select(
    ui: &mut egui::Ui,
    current: Option<&str>,
    job: &[String],
    offered: Libraries<'_>,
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
            if offered.library.is_empty() {
                ui.label(widgets::hint_text(
                    "None yet: add them in the machine library.",
                ));
            }
            for (name, machine) in offered.library {
                if ui.selectable_label(false, name).clicked() {
                    chosen = Some(MachineChoice::Copy(name.clone(), Box::new(machine.clone())));
                }
            }
            heading(ui, "System");
            for (name, machine) in offered.system {
                if ui.selectable_label(false, *name).clicked() {
                    chosen = Some(MachineChoice::Copy(
                        (*name).to_string(),
                        Box::new(machine.clone()),
                    ));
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
