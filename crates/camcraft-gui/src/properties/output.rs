//! An NC program's panel ([decision 0075]): what one machine is told, kept
//! apart from what is cut. Top to bottom it says what the NC program writes,
//! for which machine, where, and whether that is current:
//!
//! - its name;
//! - where it stands, in a sentence saying why where the document knows,
//!   with Post, the reason under it where it cannot be written, and Show in
//!   folder;
//! - Machine: the machine, chosen here, not edited: it is edited in the
//!   machine library, which the job's copy follows ([decision 0077]); its
//!   post processor, which is the machine's ([decision 0081]), shown
//!   read-only; and where the machine stands against the library, with a
//!   way to it there, or, for one not in it, a way to the library, where a
//!   machine is made;
//! - Tool numbers, where its machine is the job's: each tool it writes, with
//!   its number on the machine, typed where the machine's changer keeps it
//!   under another than its own, which is shown greyed where none is;
//! - Files: the folder, one program for each setup, for each operation or
//!   for each tool, the names of the files it writes, as posting names them,
//!   and whether it posts by itself;
//! - Setups: each setup of the job, ticked where it writes it, with its work
//!   offset and file name, and its operations where it does not take all.
//!
//! [decision 0075]: ../../../../docs/decisions/0075-nc-programs.md
//! [decision 0077]: ../../../../docs/decisions/0077-jobs-follow-their-libraries.md
//! [decision 0081]: ../../../../docs/decisions/0081-the-post-is-the-machines.md

use std::path::Path;

use camcraft_core::job::limits::output as limits;
use camcraft_core::job::quantity::Quantity;
use camcraft_core::job::{Files, NcProgram, OutputSetup, file_safe, is_file_name};
use camcraft_session::library::follow::{Libraries, Standing};
use eframe::egui;

use super::{PropAction, header};
use crate::document::{Document, OutputState, Selection};
use crate::help::Help as _;
use crate::help::topics::output as topics;
use crate::machines::choice::{MachineChoice, machine_select};
use crate::ui::field;
use crate::ui::field::choice;
use crate::ui::file_manager;
use crate::ui::form::Form;
use crate::ui::theme;
use crate::ui::typed;
use crate::ui::widgets::{self, Size, Variant, form, hint};

/// How many of the files an NC program writes are named, the rest counted.
const NAMED_FILES: usize = 4;

/// What an NC program that says nothing but its name, `name`, and its
/// machine, `machine`, writing `setups`, is, as the app makes one, its files
/// `files`, the machine's ([`Document::files_for`]): what each
/// setting shows as changed from, and goes back to, a file name typed going
/// back to the setup's own. Its machine, which setups it writes, and which of
/// their operations, are chosen, not set; nor is what was posted.
fn new_one(name: &str, machine: &str, setups: &[OutputSetup], files: Files) -> NcProgram {
    NcProgram {
        files,
        setups: setups
            .iter()
            .map(|s| OutputSetup {
                operations: s.operations.clone(),
                posted: s.posted.clone(),
                posted_operations: s.posted_operations.clone(),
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
        doc.select(Selection::Outputs);
        return;
    }
    let id = ui.id().with(("output", name));
    if header(
        ui,
        "NC program",
        id,
        name,
        (doc, Selection::Output(name.into())),
    ) {
        return;
    }
    standing(ui, doc, name, actions);
    ui.add_space(theme::SPACE_4);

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
    // Where its machine stands against the machine library, and its post.
    let standing = doc.output(name).and_then(|o| {
        let m = doc.job.machines.get(&o.machine)?;
        Some((o.machine.clone(), libraries.machine_standing(m)))
    });
    let post = doc
        .output(name)
        .and_then(|o| doc.job.post_of(o).ok())
        .map(str::to_string);
    // Its machine, where the job has it, and each tool it writes: its own
    // number, and the one the machine gives it where it gives one.
    let numbering = doc.output(name).and_then(|o| {
        let m = doc.job.machines.get(&o.machine)?;
        let tools: Vec<(String, u32, Option<u32>)> = doc
            .job
            .tools_written_by(o)
            .into_iter()
            .map(|t| {
                let own = doc.job.tools.get(t).map_or(0, |s| s.number);
                (t.to_string(), own, m.tool_numbers.get(t).copied())
            })
            .collect();
        Some((o.machine.clone(), tools))
    });
    let written = doc.output_files(name);
    // The folder its programs are written into, where that is known: the
    // job is saved, or the folder is given in full.
    let place = doc.output(name).and_then(|o| {
        let given = o
            .folder
            .as_deref()
            .is_some_and(|f| std::path::Path::new(f).is_absolute());
        (doc.path.is_some() || given).then(|| camcraft_session::output_folder(o, &doc.dir(), None))
    });
    let Some(files) = doc.output(name).map(|o| doc.files_for(&o.machine)) else {
        return;
    };
    let Some(o) = doc.output_mut(name) else {
        return;
    };
    let def = new_one(name, &o.machine, &o.setups, files);
    let mut d = Form::of(&*o, &def).keeps_none("an NC program keeps no formula");
    let mut chosen = None;

    widgets::topic_card(
        ui,
        &topics::MACHINE_CARD,
        |_| {},
        |ui| {
            form(ui, "output-machine", |ui| {
                d.row(ui, &topics::MACHINE, "machine", |ui| {
                    chosen = machine_select(ui, &o.machine, &job_machines, libraries);
                });
                widgets::row(ui, &topics::POST_PROCESSOR, |ui| match &post {
                    Some(p) => {
                        ui.label(widgets::mono(p, theme::TEXT_SM));
                        ui.label(widgets::hint_text("set on the machine"));
                    }
                    None => {
                        ui.label(widgets::hint_text("its machine is not in the job"));
                    }
                });
            });
            if let Some((machine, standing)) = &standing {
                ui.add_space(theme::SPACE_3);
                machine_line(ui, machine, standing, actions);
            }
        },
    );
    ui.add_space(theme::SPACE_3);

    let mut renumbered: Vec<(String, Option<u32>)> = Vec::new();
    if let Some((machine, tools)) = &numbering {
        renumbered = tool_numbers(ui, machine, tools);
        ui.add_space(theme::SPACE_3);
    }

    widgets::topic_card(
        ui,
        &topics::FILES_CARD,
        |_| {},
        |ui| {
            form(ui, "output-files", |ui| {
                d.row(ui, &topics::FOLDER, "folder", |ui| {
                    folder_line(ui, o.folder.as_deref(), place.as_deref());
                });
                // Under the folder, the ways to change it.
                ui.label("");
                ui.horizontal(|ui| {
                    if widgets::button(ui, Variant::Secondary, Size::Sm, None, "Choose…")
                        .help(&topics::FOLDER)
                        .clicked()
                    {
                        actions.push(PropAction::OutputFolder(name.to_string()));
                    }
                    if o.folder.is_some()
                        && widgets::button(ui, Variant::Ghost, Size::Sm, None, "Beside the job")
                            .on_hover_text("write them beside the job file again")
                            .clicked()
                    {
                        o.folder = None;
                    }
                });
                ui.end_row();
                d.row(ui, &topics::FILES, "files", |ui| {
                    choice::select(
                        ui,
                        "files",
                        &mut o.files,
                        &[Files::PerSetup, Files::PerOperation, Files::PerTool],
                        |p| files_label(*p).to_string(),
                    );
                });
                file_rows(ui, &written);
                d.row(ui, &topics::AUTO, "auto", |ui| {
                    choice::toggle(ui, &mut o.auto, "When generated and passed");
                });
            });
        },
    );
    ui.add_space(theme::SPACE_3);

    let mut ticks: Vec<(String, bool)> = Vec::new();
    // A setup it writes, to see as run on its machine: selected, and shown
    // as this program's machine runs it.
    let mut see: Option<String> = None;
    let machine = o.machine.clone();
    widgets::topic_card(
        ui,
        &topics::SETUPS,
        |_| {},
        |ui| {
            if setups.is_empty() {
                hint(ui, "The job has no setups yet.");
            }
            for (i, (setup, operations)) in setups.iter().enumerate() {
                if i > 0 {
                    ui.add_space(theme::SPACE_3);
                }
                let k = o.setups.iter().position(|s| s.name == *setup);
                let mut on = k.is_some();
                if typed::named("setup", || choice::toggle(ui, &mut on, setup.as_str()))
                    .help(&topics::SETUP)
                    .changed()
                {
                    ticks.push((setup.clone(), on));
                }
                let Some(k) = k else {
                    continue;
                };
                // One line, however long the machine's name: cut short with
                // an ellipsis, and whole on hovering.
                let see_it = ui
                    .scope(|ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                        ui.link(format!("See it run on {machine}"))
                    })
                    .inner
                    .on_hover_text(format!(
                        "Selects the setup and shows how it runs on {machine}."
                    ));
                if see_it.clicked() {
                    see = Some(setup.clone());
                }
                let Some(entry) = o.setups.get_mut(k) else {
                    continue;
                };
                setup_block(ui, &mut d, k, (name, setup, operations), entry);
            }
        },
    );
    d.apply(o);
    for (setup, on) in ticks {
        doc.write_setup(name, &setup, on);
    }
    if let Some(setup) = see {
        doc.select(Selection::Setup(setup.clone()));
        doc.run_on(&setup, &machine);
    }
    if let Some((machine, _)) = &numbering
        && let Some(m) = doc.job.machines.get_mut(machine)
    {
        for (tool, number) in renumbered {
            match number {
                Some(n) => m.tool_numbers.insert(tool, n),
                None => m.tool_numbers.remove(&tool),
            };
        }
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
    if let Some(machine) = machine {
        doc.set_output_machine(name, &machine);
    }
}

/// The card of the numbers machine `machine` gives `tools`, each a tool the
/// NC program writes with its own number and the machine's for it, where it
/// gives one: a row a tool, its number typed, or left empty for its own,
/// shown greyed. What was typed or emptied: each tool whose number on the
/// machine is now another, with it, or none for its own.
fn tool_numbers(
    ui: &mut egui::Ui,
    machine: &str,
    tools: &[(String, u32, Option<u32>)],
) -> Vec<(String, Option<u32>)> {
    let mut out = Vec::new();
    widgets::topic_card(
        ui,
        &topics::TOOL_NUMBERS,
        |_| {},
        |ui| {
            if tools.is_empty() {
                hint(ui, "It writes no tool yet.");
                return;
            }
            // Each machine's card its own form, so its fields are its own.
            form(ui, ("output-tool-numbers", machine), |ui| {
                for (tool, own, given) in tools {
                    let (now, reset) = widgets::setting_row(
                        ui,
                        tool,
                        &topics::TOOL_NUMBERS,
                        given.is_some(),
                        |ui| number_field(ui, tool, *own, *given),
                    );
                    let now = if reset { None } else { now };
                    if now != *given {
                        out.push((tool.clone(), now));
                    }
                }
            });
        },
    );
    out
}

/// The number the machine gives `tool`, `given`, in a count field from 1:
/// the tool's own, `own`, where none is given, which the row's ↺ goes back
/// to. The number as it now stands.
fn number_field(ui: &mut egui::Ui, tool: &str, own: u32, given: Option<u32>) -> Option<u32> {
    let mut n = given.unwrap_or(own);
    let r = ui
        .add(
            field::number(&mut n)
                .of(Quantity::Count)
                .within(limits::TOOL_NUMBER)
                .prefix("T")
                .setting(format!("tool_numbers.{tool}")),
        )
        .help(&topics::TOOL_NUMBERS);
    if r.changed() { Some(n) } else { given }
}

/// Room left at the end of a line in a form for a ↺.
const RESET_ROOM: f32 = 24.0;

/// The room from where `ui` draws next to the end of the line, short of a ↺,
/// in the last column of a form, which reaches to the form's right edge: as
/// narrow as can be while a new form is first sized, or what is drawn then
/// stretches the form, and the panel with it, for good.
fn room(ui: &egui::Ui) -> f32 {
    if ui.is_sizing_pass() {
        return LEAST_ROOM;
    }
    (ui.available_width() - RESET_ROOM).max(LEAST_ROOM)
}

/// The least room a cut name is given: a few characters either side of the
/// ellipsis.
const LEAST_ROOM: f32 = 80.0;

/// The settings of setup `setup`, `operations` its operations, as NC
/// program `program` writes it, `entry`, its `k`-th, in a form under its
/// tick: its work offset, its file name, and its operations, listed only
/// where it does not take all of them or the list is opened. What its fields
/// keep between frames is the program's own: two programs writing one setup
/// share none of it.
fn setup_block(
    ui: &mut egui::Ui,
    d: &mut Form<NcProgram>,
    k: usize,
    (program, setup, operations): (&str, &str, &[String]),
    entry: &mut OutputSetup,
) {
    widgets::sub_form(ui, ("output-setup", program, setup), |ui| {
        d.row(ui, &topics::WCS, &format!("setup.{k}.wcs"), |ui| {
            let offsets: Vec<_> = (54..=59).collect();
            choice::select(ui, ("wcs", program, setup), &mut entry.wcs, &offsets, |w| {
                format!("G{w}")
            });
        });
        d.row(ui, &topics::FILE, &format!("setup.{k}.file"), |ui| {
            file_field(ui, (program, setup), entry);
        });
        operations_rows(ui, d, k, (program, setup, operations), entry);
    });
}

/// The rows of a setup's form saying which of its `operations` the NC
/// program's `entry`, its `k`-th, writes: where it takes all of them, one
/// quiet word and a way to open the list; else, or once opened, All and each
/// operation, ticked where it is written, in lines as wide as the panel has
/// room for, a row of the form each, so each is as high as one line.
fn operations_rows(
    ui: &mut egui::Ui,
    d: &mut Form<NcProgram>,
    k: usize,
    (program, setup, operations): (&str, &str, &[String]),
    entry: &mut OutputSetup,
) {
    let open_id = operations_open(program, setup);
    let open = ui.data(|m| m.get_temp::<bool>(open_id).unwrap_or(false));
    let listed = open || entry.operations.is_some();
    let mut close = false;
    let mut lines: Vec<Vec<&String>> = Vec::new();
    d.row(
        ui,
        &topics::OPERATIONS,
        &format!("setup.{k}.operations"),
        |ui| {
            if !listed {
                ui.label(widgets::hint_text("All"));
                if widgets::button(ui, Variant::Ghost, Size::Sm, None, "Choose…")
                    .on_hover_text("tick them one by one")
                    .clicked()
                {
                    ui.data_mut(|m| m.insert_temp(open_id, true));
                }
                return;
            }
            lines = in_lines(ui, operations, room(ui));
            close = all_box(ui, operations, entry);
            for op in lines.first().into_iter().flatten() {
                operation_box(ui, setup, op, operations, entry);
            }
        },
    );
    for line in lines.iter().skip(1) {
        ui.label("");
        ui.horizontal(|ui| {
            for op in line {
                operation_box(ui, setup, op, operations, entry);
            }
        });
        ui.end_row();
    }
    // All ticked again, the list is put away.
    if close {
        ui.data_mut(|m| m.remove::<bool>(open_id));
    }
}

/// Where whether NC program `program`'s list of setup `setup`'s operations
/// is open is kept.
fn operations_open(program: &str, setup: &str) -> egui::Id {
    egui::Id::new(("output-operations-open", program, setup))
}

/// `operations` in lines of ticks, each line no wider than `room`, the first
/// after the All box.
fn in_lines<'a>(ui: &egui::Ui, operations: &'a [String], room: f32) -> Vec<Vec<&'a String>> {
    let spacing = ui.spacing();
    let font = egui::TextStyle::Body.resolve(ui.style());
    let wide = |text: &str| {
        let text = widgets::text_width(ui, text, &font);
        spacing.icon_width + spacing.icon_spacing + text + spacing.item_spacing.x
    };
    let mut lines: Vec<Vec<&String>> = vec![Vec::new()];
    let mut used = wide("All");
    for op in operations {
        let w = wide(op);
        // A line full goes on to the next, the gap after its last box not
        // counted; one that holds only All, if none fits beside it, stays so.
        if used > 0.0 && used + w - spacing.item_spacing.x > room {
            lines.push(Vec::new());
            used = 0.0;
        }
        if let Some(line) = lines.last_mut() {
            line.push(op);
        }
        used += w;
    }
    lines
}

/// The All box of a setup's operations, `operations`, as NC program entry
/// `entry` writes them: ticked, every operation, those added later too.
/// Whether it was ticked now.
fn all_box(ui: &mut egui::Ui, operations: &[String], entry: &mut OutputSetup) -> bool {
    let mut all = entry.operations.is_none();
    if choice::toggle(ui, &mut all, "All")
        .on_hover_text("every operation, those added later too")
        .changed()
    {
        entry.operations = if all { None } else { Some(operations.to_vec()) };
        return all;
    }
    false
}

/// Operation `op` of setup `setup`, one of its `operations`, ticked where NC
/// program entry `entry` writes it. Unticked where all are written, the rest
/// are kept, as they are now; the chosen ones are kept in the setup's order.
fn operation_box(
    ui: &mut egui::Ui,
    setup: &str,
    op: &str,
    operations: &[String],
    entry: &mut OutputSetup,
) {
    let mut on = entry.takes(op);
    if choice::toggle(ui, &mut on, op)
        .on_hover_text(format!("operation '{op}' of '{setup}'"))
        .changed()
    {
        let chosen = entry.operations.get_or_insert_with(|| operations.to_vec());
        if on {
            chosen.push(op.to_string());
            chosen.sort_by_key(|o| operations.iter().position(|x| x == o));
        } else {
            chosen.retain(|o| o != op);
        }
    }
}

/// The folder an NC program's programs are written into, `given` as it says,
/// in full where it is known, `place`, cut in the middle where it is too
/// long for the room there is, with the whole of it on hover; in words where
/// it is the job's own.
fn folder_line(ui: &mut egui::Ui, given: Option<&str>, place: Option<&Path>) {
    match (given, place) {
        (Some(_), Some(place)) => {
            let whole = place.display().to_string();
            let shown = cut_in_the_middle(ui, &whole, room(ui));
            ui.label(widgets::mono(shown, theme::TEXT_SM))
                .on_hover_text(whole);
        }
        (Some(f), None) => {
            let shown = cut_in_the_middle(ui, f, room(ui));
            ui.label(widgets::mono(shown, theme::TEXT_SM))
                .on_hover_text("in the job's folder, once it is saved");
        }
        (None, Some(place)) => {
            ui.label(widgets::hint_text("Beside the job file"))
                .on_hover_text(place.display().to_string());
        }
        (None, None) => {
            ui.label(widgets::hint_text("Beside the job file, once it is saved"));
        }
    }
}

/// `text`, in the panel's small mono type, as it reads within `room`: whole
/// where it fits, or as much of its start and end as fit about an ellipsis,
/// its end, which names the folder or the operation, the longer by one.
fn cut_in_the_middle(ui: &egui::Ui, text: &str, room: f32) -> String {
    let font = egui::FontId::monospace(theme::TEXT_SM);
    let wide = |s: &str| widgets::text_width(ui, s, &font);
    if wide(text) <= room {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let kept = |n: usize| {
        let head = n / 2;
        let tail = n - head;
        let start: String = chars.iter().take(head).collect();
        let end: String = chars.iter().skip(chars.len() - tail).collect();
        format!("{start}…{end}")
    };
    // The most characters kept that fit.
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if wide(&kept(mid)) <= room {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    kept(lo)
}

/// The gap between the lines of the list of files an NC program writes: close,
/// so they read as one list, not as settings.
const FILE_GAP: f32 = theme::SPACE_1;

/// The row of a form naming the files an NC program writes, `written`: one
/// to a line, set close as one list beside its label, which stands level
/// with the first, each cut in the middle where it is too long; the first
/// few, and how many more, all of them on hover; or that it writes none.
///
/// Both cells are drawn as high as the list, so the form, which centres a
/// cell in its row, has nothing to move: one line to a name, the list is as
/// high in the frame the form is first sized in as in every frame after.
fn file_rows(ui: &mut egui::Ui, written: &[String]) {
    if written.is_empty() {
        widgets::row(ui, &topics::WRITES, |ui| {
            ui.label(widgets::hint_text("No files yet. Tick a setup below."));
        });
        return;
    }
    let shown = if written.len() > NAMED_FILES + 1 {
        NAMED_FILES
    } else {
        written.len()
    };
    let more = written.len() - shown;
    let lines = shown + usize::from(more > 0);
    let font = egui::FontId::monospace(theme::TEXT_SM);
    let line = ui.ctx().fonts_mut(|f| f.row_height(&font));
    #[allow(clippy::cast_precision_loss)]
    let high = lines as f32 * line + (lines - 1) as f32 * FILE_GAP;
    let label = ui
        .vertical(|ui| {
            let r = ui.label(widgets::hint_text(topics::WRITES.title));
            ui.add_space((high - r.rect.height()).max(0.0));
        })
        .response
        .rect;
    let list = ui
        .vertical(|ui| {
            ui.spacing_mut().item_spacing.y = FILE_GAP;
            for file in written.iter().take(shown) {
                let cut = cut_in_the_middle(ui, file, room(ui));
                let r = ui.label(widgets::mono(&cut, theme::TEXT_SM));
                if cut != *file {
                    r.on_hover_text(file);
                }
            }
            if more > 0 {
                ui.label(
                    widgets::mono(format!("and {more} more"), theme::TEXT_SM)
                        .color(theme::egui_color(theme::text_3())),
                )
                .on_hover_text(written.join("\n"));
            }
        })
        .response
        .rect;
    crate::help::over(
        ui,
        label.union(list),
        ui.id().with("help-writes"),
        &topics::WRITES,
    );
    ui.end_row();
}

/// Where the job's machine `machine`, `standing`, stands against the machine
/// library, in a line, with a way to it there, or, where it is not there, a
/// way to the library, where a machine is made.
fn machine_line(
    ui: &mut egui::Ui,
    machine: &str,
    standing: &Standing,
    actions: &mut Vec<PropAction>,
) {
    match standing {
        Standing::Follows(place) => {
            let whose = if place.is_system() {
                format!("This program uses the System machine '{}'.", place.name())
            } else {
                format!(
                    "This program uses '{}' from the machine library.",
                    place.name()
                )
            };
            hint(ui, &whose);
            ui.add_space(theme::SPACE_2);
            if widgets::button(
                ui,
                Variant::Secondary,
                Size::Sm,
                None,
                "Show in machine library",
            )
            .on_hover_text("change it there, with its post processor and motion. Changes apply to every job that uses it")
            .clicked()
            {
                actions.push(PropAction::ShowMachine(machine.to_string()));
            }
        }
        Standing::NotInLibrary | Standing::NotLinked => {
            let why = if *standing == Standing::NotLinked {
                "This machine belongs to the job, not the machine library. Changes there don't touch it."
            } else {
                "This machine is no longer in the machine library. The job keeps its copy as it is."
            };
            hint(ui, why);
            ui.add_space(theme::SPACE_2);
            if widgets::button(
                ui,
                Variant::Secondary,
                Size::Sm,
                None,
                "Open machine library",
            )
            .on_hover_text(
                "make a machine there, then choose it here. Later changes to it apply here too",
            )
            .clicked()
            {
                actions.push(PropAction::OpenMachines);
            }
        }
        Standing::NotRead => {
            hint(
                ui,
                "The machine library could not be read, so the machine is not linked to it for now.",
            );
        }
    }
}

/// NC program state `state` in words, the one wording of it, on its panel
/// and over its dot in the tree alike: its headline, and a sentence saying
/// why, where that is known.
pub fn state_words(state: &OutputState) -> (&'static str, Option<String>) {
    match state {
        OutputState::Writing => ("Writing its programs", None),
        OutputState::NotOutput => ("Not posted yet", None),
        OutputState::Current => (
            "Up to date",
            Some("The programs in its folder match the job as it is now.".to_string()),
        ),
        OutputState::OutOfDate(why) => ("Out of date", Some(sentence(why))),
        OutputState::NotKnown(why) => (
            "Not known yet",
            Some(format!(
                "It was posted, but camcraft cannot tell yet whether it is up to date. {}",
                sentence(why)
            )),
        ),
        OutputState::NotOnDisk(why) => (
            "Not on disk",
            Some(format!(
                "{} The job has not changed since it was posted. Post it again to write its \
                 programs.",
                sentence(why)
            )),
        ),
        OutputState::ChangedOnDisk(why) => (
            "Changed on disk",
            Some(format!(
                "{} Another job may have written over it, or this job from changes that were \
                 not saved, or someone edited it. Do not run it as this job's program. Post \
                 again to replace it.",
                sentence(why)
            )),
        ),
    }
}

/// Where NC program `name` stands, in a sentence, and the Post and Show in
/// folder buttons, with why Post cannot write it under them where it cannot
/// and there is something to write: not while it is up to date, nor while it
/// is being written.
fn standing(ui: &mut egui::Ui, doc: &Document, name: &str, actions: &mut Vec<PropAction>) {
    let state = doc.output_state(name);
    let (text, why) = state_words(&state);
    ui.horizontal(|ui| {
        output_dot(ui, &state);
        ui.label(egui::RichText::new(text).strong());
    });
    if let Some(why) = why {
        hint(ui, &why);
    }
    ui.add_space(theme::SPACE_3);
    let blocker = doc.output_blocker(name);
    ui.horizontal(|ui| {
        let post = ui
            .add_enabled_ui(blocker.is_none(), |ui| {
                widgets::button(ui, Variant::Primary, Size::Md, None, "Post")
            })
            .inner
            .on_hover_text("Writes this NC program's files into its folder.")
            .on_disabled_hover_text(blocker.clone().unwrap_or_default());
        if post.clicked() {
            actions.push(PropAction::PostOutput(name.to_string()));
        }
        if widgets::button(ui, Variant::Secondary, Size::Md, None, file_manager::SHOW).clicked() {
            actions.push(PropAction::ShowOutputFolder(name.to_string()));
        }
    });
    let to_write = !matches!(state, OutputState::Current | OutputState::Writing);
    if let Some(blocker) = blocker.filter(|_| to_write) {
        ui.add_space(theme::SPACE_2);
        hint(ui, &format!("You cannot post yet. {}", sentence(&blocker)));
    } else if let Some(why) = doc.output_held(name) {
        ui.add_space(theme::SPACE_2);
        hint(
            ui,
            &format!(
                "It was not posted automatically, because a file is in the way. {why} Press \
                 Post to replace it, or give this NC program another folder or file name."
            ),
        );
    }
}

/// `words` as a sentence: its first letter a capital, a full stop after it.
fn sentence(words: &str) -> String {
    let mut chars = words.chars();
    let start: String = chars
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    format!("{start}{}.", chars.as_str())
}

/// NC program state `state` as a dot: filled in the Ok colour where it is
/// output and current, hollow in the Warn colour where it is out of date,
/// hollow in the error colour where the files in its folder are missing or
/// are not the ones the job wrote, hollow in the border's where it is not
/// output yet, hollow in the faint text's where whether it is current is
/// not known yet, as a model's is that waits, and a spinner while it is
/// written. Its hover says which, in the
/// words its panel says it in ([`state_words`]).
pub fn output_dot(ui: &mut egui::Ui, state: &OutputState) {
    let (headline, why) = state_words(state);
    let text = match why {
        Some(why) => format!("{headline}. {why}"),
        None => format!("{headline}."),
    };
    let (color, filled) = match state {
        OutputState::Writing => {
            ui.add(egui::Spinner::new().size(10.0)).on_hover_text(text);
            return;
        }
        OutputState::Current => (widgets::Level::Ok.color(), true),
        OutputState::OutOfDate(_) => (widgets::Level::Warn.color(), false),
        OutputState::NotOutput => (theme::egui_color(theme::border_strong()), false),
        OutputState::NotKnown(_) => (theme::egui_color(theme::text_3()), false),
        OutputState::NotOnDisk(_) | OutputState::ChangedOnDisk(_) => {
            (widgets::Level::Err.color(), false)
        }
    };
    widgets::status_dot(ui, color, filled).on_hover_text(text);
}

/// The name setup `setup`'s programs are named after by NC program
/// `program`: left empty, its own name made safe as a file name, shown
/// quiet; one that is not a file name is refused in the field, which says
/// why.
fn file_field(ui: &mut egui::Ui, (program, setup): (&str, &str), entry: &mut OutputSetup) {
    let now = entry.file.clone().unwrap_or_default();
    ui.add(
        field::checked(now, |typed| {
            if typed.is_empty() {
                entry.file = None;
            } else if is_file_name(typed) {
                entry.file = Some(typed.to_string());
            } else {
                return Err("a file name here is letters, digits, - and _".into());
            }
            Ok(())
        })
        .id(egui::Id::new(("output-file", program, setup)))
        .hint(file_safe(setup))
        .width(140.0),
    )
    .help(&topics::FILE);
}

/// How an NC program's files are written, in plain words.
pub fn files_label(p: Files) -> &'static str {
    match p {
        Files::PerSetup => "One for each setup",
        Files::PerOperation => "One for each operation",
        Files::PerTool => "One for each tool",
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::ui::drawn::drawn_with;

    /// A setup's list of operations opened under one NC program is not
    /// opened under another that writes the same setup.
    #[test]
    fn what_a_setups_fields_keep_is_the_programs_own() {
        let operations = ["face".to_string(), "rough".to_string()];
        let shown = |program: &str| {
            let mut o = NcProgram::new(program, "router");
            o.setups = vec![OutputSetup::new("top")];
            let def = o.clone();
            drawn_with(
                |ctx| {
                    ctx.data_mut(|d| d.insert_temp(operations_open("a", "top"), true));
                },
                |ui| {
                    let mut d = Form::of(&o, &def).keeps_none("an NC program keeps no formula");
                    let mut entry = o.setups[0].clone();
                    form(ui, "setups", |ui| {
                        setup_block(ui, &mut d, 0, (program, "top", &operations), &mut entry);
                    });
                },
            )
        };
        assert!(!shown("a").contains("Choose…"), "opened under 'a'");
        assert!(shown("b").contains("Choose…"), "not under 'b'");
    }
}
