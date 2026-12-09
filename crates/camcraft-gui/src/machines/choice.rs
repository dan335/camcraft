//! Choosing an NC program's machine: one the job already has, or one of the
//! person's machine library or the System machines, put into the job when
//! chosen, whose copy then follows it, as a tool's does ([decision 0077]).
//!
//! [decision 0077]: ../../../../docs/decisions/0077-jobs-follow-their-libraries.md

use camcraft_session::library::follow::Libraries;
use eframe::egui;

use super::Which;
use crate::ui::field::choice;
use crate::ui::widgets;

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
    let r = choice::Select::new("machine", current)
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
                Some(mine) if mine.is_empty() => {
                    list.note("None yet: add them in the machine library.");
                }
                Some(mine) => {
                    for name in mine.keys() {
                        if list.option(false, name) {
                            chosen = Some(MachineChoice::Library(Which::Mine(name.clone())));
                        }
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
    // Cut short, its whole name on hover.
    let font = egui::TextStyle::Button.resolve(ui.style());
    let wide = widgets::text_width(ui, current, &font);
    if wide > r.rect.width() - ui.spacing().icon_width - 2.0 * ui.spacing().button_padding.x {
        r.on_hover_text(current);
    }
    chosen
}
