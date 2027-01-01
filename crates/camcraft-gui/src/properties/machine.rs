//! A machine's panel in a job: what it posts with, how its programs are made
//! into files, and the setups cut on it; and a program's: where it stands, Post,
//! where its files go and which of the setup's operations it does ([decision
//! 0136]). What the machine is, its name among it, is the machine library's to
//! change.
//!
//! [decision 0136]: ../../../../docs/decisions/0136-machines-and-their-programs.md

use std::path::Path;

use camcraft_job::{Files, JobMachine, Program, file_safe, is_file_name};
use camcraft_session::library::follow::{Libraries, Standing};
use eframe::egui;

use super::PropAction;
use super::program_tools::{self, Done};
use crate::document::{Document, ProgramId, ProgramState, Selection};
use crate::machines::choice::machine_items;
use camcraft_ui::field;
use camcraft_ui::field::choice;
use camcraft_ui::file_manager;
use camcraft_ui::form::Form;
use camcraft_ui::help::Help as _;
use camcraft_ui::help::topics::program as topics;
use camcraft_ui::theme;
use camcraft_ui::typed;
use camcraft_ui::widgets::{self, Size, Variant, form, hint};

/// How many of the files a program writes are named, the rest counted.
const NAMED_FILES: usize = 4;

/// What a program that says nothing but the setup it cuts on machine `machine`
/// is, as the app makes one in a job saved as `job_name`: what each setting of
/// `p` shows as changed from, and goes back to. Its file name goes back to a
/// new one's, but is left as it is where it is one of those already, or says
/// none, as an older job's. Which operations it does is chosen, not set; nor is
/// what was posted.
fn new_one(p: &Program, machine: &str, job_name: Option<&str>) -> Program {
    let new = crate::document::default_file(job_name, &p.setup);
    let file = match &p.file {
        None => None,
        Some(f) if *f == new || *f == file_safe(&format!("{new}-{machine}")) => p.file.clone(),
        Some(_) => (new != file_safe(&p.setup)).then_some(new),
    };
    Program {
        operations: p.operations.clone(),
        posted: p.posted.clone(),
        posted_operations: p.posted_operations.clone(),
        posted_files: p.posted_files.clone(),
        file,
        ..Program::new(p.setup.clone())
    }
}

/// The panel of the job's machine `name` of `doc`, which follows `libraries`.
pub(super) fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    name: &str,
    libraries: &Libraries<'_>,
    actions: &mut Vec<PropAction>,
) {
    let Some(m) = doc.machine(name) else {
        doc.select(Selection::Programs);
        return;
    };
    let standing = libraries.machine_standing(&m.spec);
    let post = m.spec.post.clone();
    let tools = doc.program_tools(name);
    let files = doc.files_for(&post);

    // Its name is the machine library's to change, not the job's.
    ui.label(widgets::section_label("Machine"));
    ui.label(egui::RichText::new(name).strong());
    ui.add_space(theme::SPACE_3);
    widgets::topic_card(
        ui,
        &topics::MACHINE_CARD,
        |_| {},
        |ui| {
            form(ui, "job-machine", |ui| {
                widgets::row(ui, &topics::POST_PROCESSOR, |ui| {
                    ui.label(widgets::mono(&post, theme::TEXT_SM));
                });
            });
            ui.add_space(theme::SPACE_3);
            machine_line(ui, name, &standing, actions);
            ui.add_space(theme::SPACE_2);
            let r = widgets::button(ui, Variant::Secondary, Size::Sm, None, CHANGE_MACHINE)
                .on_hover_text("cut these setups on another machine instead");
            egui::Popup::menu(&r).show(|ui| {
                if let Some(choice) = machine_items(ui, &doc.job, libraries) {
                    actions.push(PropAction::UseMachine(Some(name.to_string()), choice));
                }
            });
        },
    );
    ui.add_space(theme::SPACE_3);

    let mut done = Vec::new();
    if let Some(tools) = tools.filter(|t| !t.is_empty()) {
        done = program_tools::show(ui, name, &tools, libraries);
        ui.add_space(theme::SPACE_3);
    }

    let setups: Vec<String> = doc.job.setups.iter().map(|s| s.name.clone()).collect();
    let Some(m) = doc.machine_mut(name) else {
        return;
    };
    let def = JobMachine {
        files,
        auto: false,
        ..m.clone()
    };
    let mut d = Form::of(&*m, &def).keeps_none("a machine keeps no formula");
    widgets::topic_card(
        ui,
        &topics::FILES_CARD,
        |_| {},
        |ui| {
            form(ui, "machine-files", |ui| {
                d.row(ui, &topics::FILES, "files", |ui| {
                    choice::select(
                        ui,
                        "files",
                        &mut m.files,
                        &[Files::PerSetup, Files::PerOperation, Files::PerTool],
                        |p| files_label(*p).to_string(),
                    );
                });
                d.row(ui, &topics::AUTO, "auto", |ui| {
                    choice::toggle(ui, &mut m.auto, "When generated and passed");
                });
            });
        },
    );
    ui.add_space(theme::SPACE_3);

    let mut ticks: Vec<(String, bool)> = Vec::new();
    widgets::topic_card(
        ui,
        &topics::SETUPS,
        |_| {},
        |ui| {
            if setups.is_empty() {
                hint(ui, "The job has no setups yet.");
            }
            for setup in &setups {
                let mut on = m.cuts(setup);
                if typed::named("setup", || choice::toggle(ui, &mut on, setup.as_str()))
                    .help(&topics::SETUP)
                    .changed()
                {
                    ticks.push((setup.clone(), on));
                }
            }
        },
    );
    d.apply(m);
    for (setup, on) in ticks {
        doc.cut_setup(name, &setup, on);
    }
    for done in done {
        match done {
            Done::Number(tool, number) => doc.type_tool_number(name, &tool, number),
            Done::Replace(tool, with) => actions.push(PropAction::ReplaceTool {
                tool,
                machine: Some(name.to_string()),
                with,
            }),
        }
    }
}

/// What puts another machine in the place of one of the job's.
pub const CHANGE_MACHINE: &str = "Change machine…";

/// Room left at the end of a line in a form for a ↺.
const RESET_ROOM: f32 = 24.0;

/// The panel of the program that cuts setup `setup` on machine `machine`: where
/// it stands, and how the machine cuts the setup, apart from the setup itself,
/// which is a click away.
pub(super) fn show_program(
    ui: &mut egui::Ui,
    doc: &mut Document,
    (machine, setup): (&str, &str),
    actions: &mut Vec<PropAction>,
) {
    let Some(of) = doc.job.program(machine, setup) else {
        doc.select(if doc.machine(machine).is_some() {
            Selection::Machine(machine.to_string())
        } else {
            Selection::Programs
        });
        return;
    };
    // The folder its files are written into, where that is known: the job is
    // saved, or the folder is given in full.
    let given = of
        .program
        .folder
        .as_deref()
        .is_some_and(|f| Path::new(f).is_absolute());
    let place = (doc.path.is_some() || given)
        .then(|| camcraft_session::program_folder(of.program, &doc.dir(), None));
    let (label, files) = doc.label_of(of);
    let def = new_one(of.program, machine, doc.job_name().as_deref());
    let program: ProgramId = (machine.to_string(), setup.to_string());
    let state = doc.program_state(&program);
    let blocker = doc.program_blocker(&program);
    let held = doc.program_held(&program).map(str::to_string);
    let unseen = doc.gcode_blocker(&program);
    let operations: Vec<String> = doc
        .setup(setup)
        .map(|s| s.operations.iter().map(|o| o.name.clone()).collect())
        .unwrap_or_default();
    let mut go = false;
    let mut see = false;

    ui.label(widgets::section_label("NC program"));
    // One line each, however long the names: cut short with an ellipsis,
    // and whole on hovering.
    ui.scope(|ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        ui.label(egui::RichText::new(&label).strong());
        ui.label(widgets::hint_text(format!("How {machine} cuts {setup}.")));
        go = ui
            .link(format!("Go to {setup}"))
            .on_hover_text("Selects the setup itself, with its operations.")
            .clicked();
        see = ui
            .link(format!("See it run on {machine}"))
            .on_hover_text(format!(
                "Selects the setup and shows how it runs on {machine}."
            ))
            .clicked();
    });
    ui.add_space(theme::SPACE_3);
    standing(ui, &program, &state, (blocker, held, unseen), actions);
    ui.add_space(theme::SPACE_4);
    if let Some(entry) = doc.machine_mut(machine).and_then(|m| m.program_mut(setup)) {
        let mut d = Form::of(&*entry, &def).keeps_none("a program keeps no formula");
        program_block(
            ui,
            &mut d,
            (machine, setup, &operations),
            (entry, place.as_deref(), &files),
            actions,
        );
        d.apply(entry);
    }
    if go || see {
        doc.select(Selection::Setup(setup.to_string()));
    }
    if see {
        doc.run_on(setup, machine);
    }
}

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

/// The settings of the program that cuts setup `setup`, `operations` its
/// operations, on machine `machine`, `entry`, in a form: its work offset, its
/// folder, `place` in full where it is known, its file name and the `files` it
/// writes, and its operations, listed only where it does not take all of them or
/// the list is opened. What its fields keep between frames is the program's own:
/// two programs that cut one setup share none of it.
fn program_block(
    ui: &mut egui::Ui,
    d: &mut Form<Program>,
    (machine, setup, operations): (&str, &str, &[String]),
    (entry, place, files): (&mut Program, Option<&Path>, &[String]),
    actions: &mut Vec<PropAction>,
) {
    form(ui, ("program", machine, setup), |ui| {
        d.row(ui, &topics::WCS, "wcs", |ui| {
            let offsets: Vec<_> = (54..=59).collect();
            choice::select(ui, ("wcs", machine, setup), &mut entry.wcs, &offsets, |w| {
                format!("G{w}")
            });
        });
        d.row(ui, &topics::FOLDER, "folder", |ui| {
            folder_line(ui, entry.folder.as_deref(), place);
        });
        // Under the folder, the ways to change it and to see it.
        ui.label("");
        ui.horizontal(|ui| {
            if widgets::button(ui, Variant::Secondary, Size::Sm, None, "Choose…")
                .help(&topics::FOLDER)
                .clicked()
            {
                actions.push(PropAction::ProgramFolder(machine.into(), setup.into()));
            }
            if entry.folder.is_some()
                && widgets::button(ui, Variant::Ghost, Size::Sm, None, "Beside the job")
                    .on_hover_text("write them beside the job file again")
                    .clicked()
            {
                entry.folder = None;
            }
        });
        ui.end_row();
        d.row(ui, &topics::FILE, "file", |ui| {
            file_field(ui, (machine, setup), entry);
        });
        file_rows(ui, files);
        operations_rows(ui, d, (machine, setup, operations), entry);
    });
}

/// The rows of a program's form saying which of its setup's `operations`
/// `entry` does: where it takes all of them, one
/// quiet word and a way to open the list; else, or once opened, All and each
/// operation, ticked where it is written, in lines as wide as the panel has
/// room for, a row of the form each, so each is as high as one line.
fn operations_rows(
    ui: &mut egui::Ui,
    d: &mut Form<Program>,
    (machine, setup, operations): (&str, &str, &[String]),
    entry: &mut Program,
) {
    let open_id = operations_open(machine, setup);
    let open = ui.data(|m| m.get_temp::<bool>(open_id).unwrap_or(false));
    let listed = open || entry.operations.is_some();
    let mut close = false;
    let mut lines: Vec<Vec<&String>> = Vec::new();
    d.row(ui, &topics::OPERATIONS, "operations", |ui| {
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
    });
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

/// Where whether the list of setup `setup`'s operations is open, for its program
/// on machine `machine`, is kept.
fn operations_open(machine: &str, setup: &str) -> egui::Id {
    egui::Id::new(("program-operations-open", machine, setup))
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

/// The All box of a setup's operations, `operations`, as program `entry`
/// does them: ticked, every operation, those added later too.
/// Whether it was ticked now.
fn all_box(ui: &mut egui::Ui, operations: &[String], entry: &mut Program) -> bool {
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

/// Operation `op` of setup `setup`, one of its `operations`, ticked where
/// program `entry` does it. Unticked where all are done, the rest
/// are kept, as they are now; the chosen ones are kept in the setup's order.
fn operation_box(
    ui: &mut egui::Ui,
    setup: &str,
    op: &str,
    operations: &[String],
    entry: &mut Program,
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

/// The folder a setup's programs are written into, `given` as it says,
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

/// The gap between the lines of the list of files a program writes: close,
/// so they read as one list, not as settings.
const FILE_GAP: f32 = theme::SPACE_1;

/// The row of a form naming the files a program writes, `written`: one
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
            ui.label(widgets::hint_text(
                "No files yet: none of its operations are on.",
            ));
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
    camcraft_ui::help::over(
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
        Standing::Follows(_) => {
            hint(
                ui,
                "Its name, post processor and tool table are set in the machine library.",
            );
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
            .on_hover_text("make a machine there, then choose it with Change machine…")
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

/// What shows a program's G-code is called, and says, here and in the tree.
pub const VIEW_GCODE: &str = "View G-code";
pub const VIEW_GCODE_SAID: &str =
    "Shows this program's G-code under the view. Click a line to see the cut it makes.";

/// Program state `state` in words, the one wording of it, on its panel
/// and over its dot in the tree alike: its headline, and a sentence saying
/// why, where that is known.
pub fn state_words(state: &ProgramState) -> (&'static str, Option<String>) {
    match state {
        ProgramState::Writing => ("Writing its files", None),
        ProgramState::NotPosted => ("Not posted yet", None),
        ProgramState::Current => (
            "Up to date",
            Some("The programs in its folder match the job as it is now.".to_string()),
        ),
        ProgramState::OutOfDate(why) => ("Out of date", Some(sentence(why))),
        ProgramState::NotKnown(why) => (
            "Not known yet",
            Some(format!(
                "It was posted, but camcraft cannot tell yet whether it is up to date. {}",
                sentence(why)
            )),
        ),
        ProgramState::NotOnDisk(why) => (
            "Not on disk",
            Some(format!(
                "{} The job has not changed since it was posted. Post it again to write its \
                 programs.",
                sentence(why)
            )),
        ),
        ProgramState::ChangedOnDisk(why) => (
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

/// Where `program` stands, `state`, in a sentence, and the Post and Show in
/// folder buttons, with why Post cannot write it, `blocker`, under them where it
/// cannot and there is something to write: not while it is up to date, nor while
/// it is being written; or why it did not post by itself, `held`. Between them, View
/// G-code, off where there is none to show, `unseen` saying why.
fn standing(
    ui: &mut egui::Ui,
    program: &ProgramId,
    state: &ProgramState,
    (blocker, held, unseen): (Option<String>, Option<String>, Option<String>),
    actions: &mut Vec<PropAction>,
) {
    let (text, why) = state_words(state);
    ui.horizontal(|ui| {
        program_dot(ui, state);
        ui.label(egui::RichText::new(text).strong());
    });
    if let Some(why) = why {
        hint(ui, &why);
    }
    ui.add_space(theme::SPACE_3);
    ui.horizontal(|ui| {
        let post = ui
            .add_enabled_ui(blocker.is_none(), |ui| {
                widgets::button(ui, Variant::Primary, Size::Md, None, "Post")
            })
            .inner
            .on_hover_text("Writes this program into its folder.")
            .on_disabled_hover_text(blocker.clone().unwrap_or_default());
        if post.clicked() {
            actions.push(PropAction::Post(program.clone()));
        }
        let view = ui
            .add_enabled_ui(unseen.is_none(), |ui| {
                widgets::button(ui, Variant::Secondary, Size::Md, None, VIEW_GCODE)
            })
            .inner
            .on_hover_text(VIEW_GCODE_SAID)
            .on_disabled_hover_text(unseen.unwrap_or_default());
        if view.clicked() {
            actions.push(PropAction::ShowGcode(program.clone()));
        }
        if widgets::button(ui, Variant::Secondary, Size::Md, None, file_manager::SHOW).clicked() {
            actions.push(PropAction::ShowFolder(program.clone()));
        }
    });
    let to_write = !matches!(state, ProgramState::Current | ProgramState::Writing);
    if let Some(blocker) = blocker.filter(|_| to_write) {
        ui.add_space(theme::SPACE_2);
        hint(ui, &format!("You cannot post yet. {}", sentence(&blocker)));
    } else if let Some(why) = held {
        ui.add_space(theme::SPACE_2);
        hint(
            ui,
            &format!(
                "It was not posted automatically, because a file is in the way. {why} Press \
                 Post to replace it, or give it another folder or file name."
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

/// Program state `state` as a dot: filled in the Ok colour where it is
/// posted and current, hollow in the Warn colour where it is out of date,
/// hollow in the error colour where the files in its folder are missing or
/// are not the ones the job wrote, hollow in the border's where it is not
/// posted yet, hollow in the faint text's where whether it is current is
/// not known yet, as a model's is that waits, and a spinner while it is
/// written. Its hover says which, in the
/// words its panel says it in ([`state_words`]).
pub fn program_dot(ui: &mut egui::Ui, state: &ProgramState) {
    let (headline, why) = state_words(state);
    let text = match why {
        Some(why) => format!("{headline}. {why}"),
        None => format!("{headline}."),
    };
    let (color, filled) = match state {
        ProgramState::Writing => {
            ui.add(egui::Spinner::new().size(10.0)).on_hover_text(text);
            return;
        }
        ProgramState::Current => (widgets::Level::Ok.color(), true),
        ProgramState::OutOfDate(_) => (widgets::Level::Warn.color(), false),
        ProgramState::NotPosted => (theme::egui_color(theme::border_strong()), false),
        ProgramState::NotKnown(_) => (theme::egui_color(theme::text_3()), false),
        ProgramState::NotOnDisk(_) | ProgramState::ChangedOnDisk(_) => {
            (widgets::Level::Err.color(), false)
        }
    };
    widgets::status_dot(ui, color, filled).on_hover_text(text);
}

/// The name the files of the program that cuts setup `setup` on machine
/// `machine` are named after: left empty, its own name made safe as a file name, shown
/// quiet; one that is not a file name is refused in the field, which says
/// why.
fn file_field(ui: &mut egui::Ui, (machine, setup): (&str, &str), entry: &mut Program) {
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
        .id(egui::Id::new(("program-file", machine, setup)))
        .hint(file_safe(setup))
        .width(140.0),
    )
    .help(&topics::FILE);
}

/// How a machine's programs are made into files, in plain words.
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
    use camcraft_ui::drawn::drawn_with;

    /// A setup's list of operations opened on one machine's program is not
    /// opened on another's that cuts the same setup.
    #[test]
    fn what_a_programs_fields_keep_is_its_own() {
        let operations = ["face".to_string(), "rough".to_string()];
        let shown = |machine: &str| {
            let mut entry = Program::new("top");
            let def = entry.clone();
            drawn_with(
                |ctx| {
                    ctx.data_mut(|d| d.insert_temp(operations_open("a", "top"), true));
                },
                |ui| {
                    let mut d = Form::of(&entry, &def).keeps_none("a program keeps no formula");
                    program_block(
                        ui,
                        &mut d,
                        (machine, "top", &operations),
                        (&mut entry, None, &[]),
                        &mut Vec::new(),
                    );
                },
            )
        };
        // The folder's own Choose…, and the operations' where they are put away.
        let ways = |machine: &str| shown(machine).matches("Choose…").count();
        assert_eq!(ways("a"), 1, "opened on 'a'");
        assert_eq!(ways("b"), 2, "not on 'b'");
    }
}
