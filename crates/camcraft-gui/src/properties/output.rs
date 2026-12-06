//! An NC program's panel ([decision 0075]): what is a machine's, kept apart
//! from what is cut. Its name; its machine, folder and programs, and whether
//! it posts by itself; and the setups it writes, each ticked or not, with its
//! work offset, file name and operations. Above them, where it stands, a Post
//! button, disabled with the reason where it cannot be written, and Show in
//! folder.
//!
//! The machine is chosen here, not edited: it is edited in the machine
//! library, which the job's copy follows ([decision 0077]), its post with it,
//! which is the machine's ([decision 0081]) and shown beside it. Under the
//! Machine row, where it stands against the library, with a way there, or,
//! for one not in it, a way to add it.
//!
//! [decision 0075]: ../../../../docs/decisions/0075-nc-programs.md
//! [decision 0077]: ../../../../docs/decisions/0077-jobs-follow-their-libraries.md
//! [decision 0081]: ../../../../docs/decisions/0081-the-post-is-the-machines.md

use camcraft_core::job::{Files, NcProgram, OutputSetup, file_safe, is_file_name};
use camcraft_session::library::follow::{Libraries, Standing};
use eframe::egui;

use super::{PropAction, header, renamed};
use crate::document::{Document, OutputState, Selection};
use crate::help::topics::output as topics;
use crate::machines::choice::{MachineChoice, machine_select};
use crate::ui::defaults::Defaults;
use crate::ui::file_manager;
use crate::ui::theme;
use crate::ui::widgets::{self, Size, Variant, form, hint};

/// What an NC program that says nothing but its name, `name`, and its
/// machine, `machine`, writing `setups`, is, as the app makes one: what each
/// setting shows as changed from, and goes back to, a file name typed going
/// back to the setup's own. Its machine, which setups it writes, and which of
/// their operations, are chosen, not set; nor is what was posted.
fn new_one(name: &str, machine: &str, setups: &[OutputSetup]) -> NcProgram {
    NcProgram {
        files: Files::PerSetup,
        setups: setups
            .iter()
            .map(|s| OutputSetup {
                operations: s.operations.clone(),
                posted: s.posted.clone(),
                ..OutputSetup::new(s.name.clone())
            })
            .collect(),
        ..NcProgram::new(name, machine)
    }
}

/// The panel of NC program `name` of `doc`; its machine chosen from the job's
/// own and `libraries`, and following them.
pub(super) fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    name: &str,
    libraries: &Libraries<'_>,
    actions: &mut Vec<PropAction>,
) {
    if doc.output(name).is_none() {
        doc.selection = Selection::Outputs;
        return;
    }
    let id = ui.id().with(("output", name));
    if let Some(to) = header(
        ui,
        "NC program",
        id,
        name,
        (doc.id, Selection::Output(name.into())),
    ) {
        let r = doc.rename_output(name, &to);
        renamed(doc, r);
        return;
    }
    standing(ui, doc, name, actions);
    ui.add_space(theme::SPACE_3);

    let job_machines: Vec<String> = doc.job.machines.keys().cloned().collect();
    let setups: Vec<(String, Vec<String>)> = doc
        .job
        .setups
        .iter()
        .map(|s| {
            (
                s.name.clone(),
                s.operations.iter().map(|o| o.name.clone()).collect(),
            )
        })
        .collect();
    let beside = doc.path.is_some();
    // Where its machine stands against the machine library, and its post.
    let standing = doc.output(name).and_then(|o| {
        let m = doc.job.machines.get(&o.machine)?;
        Some((o.machine.clone(), libraries.machine_standing(m)))
    });
    let post = doc
        .output(name)
        .and_then(|o| doc.job.post_of(o).ok())
        .map(str::to_string);
    let Some(o) = doc.output_mut(name) else {
        return;
    };
    let def = new_one(name, &o.machine, &o.setups);
    let mut d = Defaults::of(&*o, &def);
    let mut chosen = None;
    form(ui, "output", |ui| {
        d.row(ui, &topics::MACHINE, "machine", |ui| {
            chosen = machine_select(ui, &o.machine, &job_machines, libraries);
        });
        d.row(ui, &topics::POST, "post", |ui| {
            match &post {
                Some(p) => ui.label(widgets::mono(p, theme::TEXT_SM)),
                None => ui.label(widgets::hint_text("its machine is not in the job")),
            }
            .on_hover_text("its machine's: change it in the machine library");
        });
        d.row(ui, &topics::FOLDER, "folder", |ui| {
            if widgets::button(ui, Variant::Secondary, Size::Sm, None, "Choose…").clicked() {
                actions.push(PropAction::OutputFolder(name.to_string()));
            }
            match &o.folder {
                Some(f) => {
                    ui.label(widgets::mono(f, theme::TEXT_SM));
                    if widgets::button(ui, Variant::Ghost, Size::Sm, None, "Beside the job")
                        .clicked()
                    {
                        o.folder = None;
                    }
                }
                None if beside => {
                    hint(ui, "beside the job file");
                }
                None => {
                    hint(ui, "beside the job file, once it is saved");
                }
            }
        });
        d.row(ui, &topics::FILES, "files", |ui| {
            widgets::select(
                ui,
                "files",
                &mut o.files,
                &[Files::PerSetup, Files::PerOperation],
                |p| files_label(*p).to_string(),
            );
        });
        d.row(ui, &topics::AUTO, "auto", |ui| {
            ui.checkbox(&mut o.auto, "When generated and passed");
        });
    });

    if let Some((machine, standing)) = &standing {
        ui.add_space(theme::SPACE_2);
        machine_line(ui, machine, standing, actions);
    }
    ui.add_space(theme::SPACE_4);
    ui.label(widgets::section_label("Setups"));
    ui.add_space(theme::SPACE_2);
    let mut ticks: Vec<(String, bool)> = Vec::new();
    for (setup, operations) in &setups {
        let k = o.setups.iter().position(|s| s.name == *setup);
        let mut on = k.is_some();
        if ui.checkbox(&mut on, setup).changed() {
            ticks.push((setup.clone(), on));
        }
        let Some(k) = k else {
            continue;
        };
        let Some(entry) = o.setups.get_mut(k) else {
            continue;
        };
        ui.indent(("output-setup", setup), |ui| {
            form(ui, ("output-setup-form", setup), |ui| {
                d.row(ui, &topics::WCS, &format!("setup.{k}.wcs"), |ui| {
                    let offsets: Vec<_> = (54..=59).collect();
                    widgets::select(ui, ("wcs", setup), &mut entry.wcs, &offsets, |w| {
                        format!("G{w}")
                    });
                });
                d.row(ui, &topics::FILE, &format!("setup.{k}.file"), |ui| {
                    file_field(ui, setup, entry);
                });
                d.row(
                    ui,
                    &topics::OPERATIONS,
                    &format!("setup.{k}.operations"),
                    |ui| {
                        operations_field(ui, setup, operations, entry);
                    },
                );
            });
        });
        ui.add_space(theme::SPACE_2);
    }
    if setups.is_empty() {
        hint(ui, "The job has no setups yet.");
    }
    d.apply(o);
    for (setup, on) in ticks {
        doc.write_setup(name, &setup, on);
    }

    // A machine of the library or the System ones is put into the job by
    // the app, which gives it an id to follow where it has none.
    let machine = match chosen {
        Some(MachineChoice::Job(own)) => Some(own),
        Some(MachineChoice::Library(which)) => {
            actions.push(PropAction::UseMachine(name.to_string(), which));
            None
        }
        None => None,
    };
    if let (Some(machine), Some(o)) = (machine, doc.output_mut(name)) {
        o.machine = machine;
    }
}

/// Where the job's machine `machine`, `standing`, stands against the machine
/// library, in a line, with a way there, or a way to add it where it is not
/// there.
fn machine_line(
    ui: &mut egui::Ui,
    machine: &str,
    standing: &Standing,
    actions: &mut Vec<PropAction>,
) {
    ui.horizontal_wrapped(|ui| match standing {
        Standing::Follows(place) => {
            let whose = if place.is_system() {
                "the System machine"
            } else {
                "the machine library's"
            };
            hint(
                ui,
                &format!("Its machine follows {whose} '{}'.", place.name()),
            );
            if widgets::button(
                ui,
                Variant::Ghost,
                Size::Sm,
                None,
                "Show in machine library",
            )
            .on_hover_text("edit it there, how it moves too: every job that has it follows")
            .clicked()
            {
                actions.push(PropAction::ShowMachine(machine.to_string()));
            }
        }
        Standing::NotInLibrary | Standing::NotLinked => {
            let why = if *standing == Standing::NotLinked {
                format!(
                    "Its machine, '{machine}', is the job's own, not from the machine library: \
                     nothing there changes it."
                )
            } else {
                format!(
                    "Its machine, '{machine}', is no longer in the machine library: the job \
                     keeps its copy as it is."
                )
            };
            hint(ui, &why);
            if widgets::button(
                ui,
                Variant::Secondary,
                Size::Sm,
                None,
                "Add to machine library",
            )
            .on_hover_text("a machine of your own made of it, which the job then follows")
            .clicked()
            {
                actions.push(PropAction::AddMachine(machine.to_string()));
            }
        }
        Standing::NotRead => {
            hint(
                ui,
                "The machine library could not be read, so its machine does not follow it now.",
            );
        }
    });
}

/// Where NC program `name` stands, and the Post and Show in folder buttons.
fn standing(ui: &mut egui::Ui, doc: &Document, name: &str, actions: &mut Vec<PropAction>) {
    let (text, why) = match doc.output_state(name) {
        OutputState::Writing => ("Writing its programs".to_string(), None),
        OutputState::NotOutput => ("Not output yet".to_string(), None),
        OutputState::Current => ("Output, and still what the job makes".to_string(), None),
        OutputState::OutOfDate(why) => ("Out of date".to_string(), Some(why)),
        OutputState::NotKnown(why) => ("Not known yet".to_string(), Some(why)),
    };
    ui.horizontal(|ui| {
        output_dot(ui, &doc.output_state(name));
        ui.label(egui::RichText::new(text).strong());
    });
    if let Some(why) = why {
        hint(ui, &why);
    }
    ui.add_space(theme::SPACE_2);
    let blocker = doc.output_blocker(name);
    ui.horizontal(|ui| {
        let post = ui
            .add_enabled_ui(blocker.is_none(), |ui| {
                widgets::button(ui, Variant::Primary, Size::Md, None, "Post")
            })
            .inner
            .on_hover_text("writes its programs into its folder")
            .on_disabled_hover_text(blocker.unwrap_or_default());
        if post.clicked() {
            actions.push(PropAction::PostOutput(name.to_string()));
        }
        if widgets::button(ui, Variant::Secondary, Size::Md, None, file_manager::SHOW).clicked() {
            actions.push(PropAction::ShowOutputFolder(name.to_string()));
        }
    });
}

/// NC program state `state` as a dot: filled in the Ok colour where it is
/// output and current, hollow in the Warn colour where it is out of date,
/// hollow in the border's where it is not output yet, hollow in the faint
/// text's where whether it is current is not known yet, as a model's is that
/// waits, and a spinner while it is written. Its hover says which.
pub fn output_dot(ui: &mut egui::Ui, state: &OutputState) {
    let (color, filled, text) = match state {
        OutputState::Writing => {
            ui.add(egui::Spinner::new().size(10.0))
                .on_hover_text("writing its programs");
            return;
        }
        OutputState::Current => (
            widgets::Level::Ok.color(),
            true,
            "output, and still what the job makes".to_string(),
        ),
        OutputState::OutOfDate(why) => (
            widgets::Level::Warn.color(),
            false,
            format!("out of date: {why}"),
        ),
        OutputState::NotOutput => (
            theme::egui_color(theme::border_strong()),
            false,
            "not output yet".to_string(),
        ),
        OutputState::NotKnown(why) => (
            theme::egui_color(theme::text_3()),
            false,
            format!("output, but whether it is current is not known yet: {why}"),
        ),
    };
    widgets::status_dot(ui, color, filled).on_hover_text(text);
}

/// The name a setup's programs are named after, typed: left empty, its own
/// name made safe as a file name, shown greyed; one that is not a file name
/// is kept in the field, said so, and not taken.
fn file_field(ui: &mut egui::Ui, setup: &str, entry: &mut OutputSetup) {
    let id = egui::Id::new(("output-file", setup));
    let mut text = ui
        .data(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| entry.file.clone().unwrap_or_default());
    let r = ui.add(
        egui::TextEdit::singleline(&mut text)
            .hint_text(file_safe(setup))
            .desired_width(160.0),
    );
    let typed = text.trim();
    if typed.is_empty() {
        entry.file = None;
        ui.data_mut(|d| d.remove::<String>(id));
    } else if is_file_name(typed) {
        entry.file = Some(typed.to_string());
        ui.data_mut(|d| d.remove::<String>(id));
    } else {
        if r.has_focus() || r.lost_focus() {
            ui.data_mut(|d| d.insert_temp(id, text.clone()));
        }
        ui.label(widgets::error_text("letters, digits, - and _"));
    }
}

/// Which of a setup's `operations` an NC program's `entry` writes: all of
/// them, those added later too, or those ticked one by one.
fn operations_field(
    ui: &mut egui::Ui,
    setup: &str,
    operations: &[String],
    entry: &mut OutputSetup,
) {
    ui.horizontal_wrapped(|ui| {
        let mut all = entry.operations.is_none();
        if ui
            .checkbox(&mut all, "All")
            .on_hover_text("every operation, those added later too")
            .changed()
        {
            entry.operations = if all { None } else { Some(operations.to_vec()) };
        }
        if let Some(chosen) = &mut entry.operations {
            for op in operations {
                let mut on = chosen.contains(op);
                if ui
                    .checkbox(&mut on, op)
                    .on_hover_text(format!("operation '{op}' of '{setup}'"))
                    .changed()
                {
                    if on {
                        chosen.push(op.clone());
                        // In the setup's order.
                        chosen.sort_by_key(|o| operations.iter().position(|x| x == o));
                    } else {
                        chosen.retain(|o| o != op);
                    }
                }
            }
        }
    });
}

/// How an NC program's files are written, in plain words.
pub fn files_label(p: Files) -> &'static str {
    match p {
        Files::PerSetup => "One for each setup",
        Files::PerOperation => "One for each operation",
    }
}
