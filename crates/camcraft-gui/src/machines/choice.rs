//! Choosing an NC program's machine: one the job already has, or one of the
//! person's machine library or the System machines, put into the job when
//! chosen, whose copy then follows it, as a tool's does ([decision 0077]).
//!
//! [decision 0077]: ../../../../docs/decisions/0077-jobs-follow-their-libraries.md

use camcraft_job::Job;
use camcraft_session::library::follow::Libraries;
use eframe::egui;

use super::Which;
use camcraft_ui::field::choice;
use camcraft_ui::widgets;

/// What a job with no NC program asks for, in the tree and on the panel.
pub const CHOOSE_A_MACHINE: &str = "Choose a machine…";

/// What makes a machine, in the lists machines are chosen from.
const NEW_MACHINE: &str = "New machine…";

/// What was chosen for an NC program's machine: it has one, always
/// ([decision 0081]).
///
/// [decision 0081]: ../../../../docs/decisions/0081-the-post-is-the-machines.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MachineChoice {
    /// One of the job's own machines, by name.
    Job(String),
    /// A machine of the library or the System ones, to put into the job.
    Library(Which),
    /// One not made yet: made in the machine library, then used.
    New,
}

/// The items of a menu that adds an NC program: each machine it can be on,
/// the job's own that no NC program is on, then the person's and the System
/// ones of `offered`, and a new one. What was chosen, if anything.
pub fn machine_items(
    ui: &mut egui::Ui,
    job: &Job,
    offered: &Libraries<'_>,
) -> Option<MachineChoice> {
    let mut chosen = None;
    let mut item = |ui: &mut egui::Ui, name: &str, choice: MachineChoice| {
        if ui.button(name).clicked() {
            chosen = Some(choice);
            ui.close();
        }
    };
    // One that follows a machine offered below is that machine.
    let offered_below = |id: Option<&str>| {
        let mine = offered.machines.into_iter().flat_map(|m| m.values());
        let system = offered.system_machines.iter().map(|(_, m)| m);
        id.is_some() && mine.chain(system).any(|m| m.id.as_deref() == id)
    };
    let own: Vec<&String> = job
        .machines
        .iter()
        .filter(|(name, m)| {
            !offered_below(m.id.as_deref()) && job.outputs.iter().all(|o| o.machine != **name)
        })
        .map(|(name, _)| name)
        .collect();
    if !own.is_empty() {
        ui.label(widgets::section_label("In this job"));
        for name in own {
            item(ui, name, MachineChoice::Job(name.clone()));
        }
        ui.separator();
    }
    ui.label(widgets::section_label("My machines"));
    match offered.machines {
        None => {
            ui.label(widgets::hint_text("The machine library could not be read."));
        }
        Some(mine) => {
            for name in mine.keys() {
                item(ui, name, MachineChoice::Library(Which::Mine(name.clone())));
            }
            item(ui, NEW_MACHINE, MachineChoice::New);
        }
    }
    ui.separator();
    ui.label(widgets::section_label("System"));
    for (name, _) in offered.system_machines {
        let which = Which::System((*name).to_string());
        item(ui, name, MachineChoice::Library(which));
    }
    chosen
}

/// The NC program's machine, `current`, in a list that drops to offer every
/// other, under a heading for where it comes from: the job's own, named in
/// `job`, then the person's machines and the System ones of `offered`. What
/// was chosen, if anything.
pub fn machine_select(
    ui: &mut egui::Ui,
    current: &str,
    job: &[String],
    offered: &Libraries<'_>,
) -> Option<MachineChoice> {
    let mut chosen = None;
    choice::Select::new("machine", current)
        .width(220.0)
        // A long name is cut short, not let widen the panel: the whole of it
        // on hover.
        .truncate()
        .show(ui, |list| {
            if !job.is_empty() {
                list.heading("In this job");
                for name in job {
                    if list.option(current == name, name) {
                        chosen = Some(MachineChoice::Job(name.clone()));
                    }
                }
            }
            list.heading("My machines");
            match offered.machines {
                None => list.note("The machine library could not be read."),
                Some(mine) => {
                    for name in mine.keys() {
                        if list.option(false, name) {
                            chosen = Some(MachineChoice::Library(Which::Mine(name.clone())));
                        }
                    }
                    if list.option(false, NEW_MACHINE) {
                        chosen = Some(MachineChoice::New);
                    }
                }
            }
            list.heading("System");
            for (name, _) in offered.system_machines {
                if list.option(false, *name) {
                    chosen = Some(MachineChoice::Library(Which::System((*name).to_string())));
                }
            }
        });
    chosen
}
