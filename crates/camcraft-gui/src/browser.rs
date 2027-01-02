//! The job's tree: the Job itself, with its unit beside it; Variables;
//! Models, the shapes; Layouts, each with its Stocks and its Models, each a
//! model where the layout places it ([decision 0091]); Setups, each with its
//! operations; and NC programs, the machines the job is cut on, each with its
//! programs, one for each setup it cuts ([decision 0136]).
//!
//! Clicking selects, and the properties panel edits what is selected; the
//! Job, the tree's title, or a click on the tree's empty space, selects the
//! job itself. The + at the right end of a row that can have something
//! added adds it, or opens a menu of what it can; the + key does the same
//! for the row chosen. The + selects nothing. A right-click selects its
//! row, then opens its menu, which adds too, and copies, moves and removes.
//! Each setup shows where it stands: not run, running, verified, with
//! warnings, refused, or out of date since it ran, for whichever of its
//! machines asks most to be looked at. Each program shows whether it has
//! been posted and is still what the job makes ([decision 0075]). How each
//! row is drawn is [`look`]'s ([decision 0095]).
//!
//! [decision 0075]: ../../../docs/decisions/0075-nc-programs.md
//! [decision 0091]: ../../../docs/decisions/0091-layouts.md
//! [decision 0095]: ../../../docs/decisions/0095-how-the-tree-is-drawn.md
//! [decision 0136]: ../../../docs/decisions/0136-machines-and-their-programs.md

use std::cell::RefCell;

use camcraft_job::{
    ExpressionOf, JobMachine, LengthUnit, Operation, ProgramOf, Setup, Shape, StrategySpec,
};
use camcraft_session::library::follow::Libraries;
use eframe::egui;

use crate::document::progress::{Doing, Part};
use crate::document::{
    Carry, Document, Level, ModelSlot, ModelsFor, NewFixture, OpStatus, ProgramId, Selection,
    Status, nothing_to_generate,
};
use crate::machines::choice::{CHOOSE_A_MACHINE, MachineChoice, machine_items};
use crate::progress;
use crate::properties::{CHANGE_MACHINE, FixtureAdd, VIEW_GCODE, VIEW_GCODE_SAID, program_dot};
use camcraft_ui::file_manager;
use camcraft_ui::help::{Help as _, topics};
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, hint_text};
use camcraft_view::scene::clock;

mod drag;
mod look;

// What the playhead's mark says, which the tests of the app look for.
#[cfg(all(test, feature = "ui-snapshots"))]
pub(crate) use look::PLAYHEAD_HERE;
use look::{Adds, Kind, Look, Piece, Rank, Row, Style};

/// Something the tree asks the app to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrowserAction {
    /// Save the job.
    Save,
    /// Show the job's file in the system's file manager.
    ShowJob,
    /// Open the job's log.
    ShowLog,
    /// Select what it names, as its row does, and open the checks of its
    /// setup: of its run for the machine named, or the one it is shown for.
    ShowChecks(Selection, Option<String>),
    /// Pick model files to add, for what they are for: the job, or a
    /// setup's fixtures.
    AddModels(ModelsFor),
    /// Find model `name`'s file.
    Locate(String),
    /// Show model `name`'s file in the system's file manager.
    Show(String),
    /// Generate setup `name` again, as asked: whatever stopped it let go.
    Generate(String),
    /// Generate every setup again, as asked.
    GenerateAll,
    /// Stop generating setup `name`.
    Stop(String),
    /// Put this machine into the job.
    AddMachine(MachineChoice),
    /// Put a machine in the place of the job's machine of this name.
    ChangeMachine(String, MachineChoice),
    /// Write this program.
    Post(ProgramId),
    /// Write every program.
    PostAll,
    /// Show this program's G-code in the dock.
    ShowGcode(ProgramId),
    /// Show the folder this program is written into in the system's file
    /// manager.
    ShowFolder(ProgramId),
    /// Write a program that resumes setup `name` at the start of its
    /// operation at this place in the order cut, from 0
    /// ([`camcraft_session::resume`]).
    Resume(String, usize),
}

/// A change to the job, applied once the tree is drawn.
enum Edit {
    /// Select a row alone, as a plain click does.
    Select(Selection),
    /// Add a row to the selection, or take it out, as a Ctrl click does
    /// ([`Document::select_also`]).
    SelectAlso(Selection),
    /// Select every row from the one last clicked to this, as a Shift click
    /// does ([`Document::select_through`]).
    SelectThrough(Selection),
    /// Select a row right-clicked, keeping the others where it is one of
    /// several selected ([`Document::select_keeping`]).
    SelectKeeping(Selection),
    /// Delete every row selected, as the Delete key does
    /// ([`Document::delete_selected`]).
    DeleteSelected,
    /// Duplicate every row selected.
    DuplicateSelected,
    /// Turn every operation selected on or off.
    EnableSelected(bool),
    AddVariable,
    /// Select a variable, its name ready to type over in its panel.
    RenameVariable(String),
    /// Delete a variable, asking first where formulas read it.
    DeleteVariable(String),
    /// Add a stock to a layout.
    AddStock(String),
    AddLayout,
    DuplicateLayout(String),
    RemoveLayout(String),
    /// Make a model of the job a part of a layout: the layout's name, the
    /// model's. A model the layout holds already is added again, set clear
    /// of the others.
    AddPart(String, String),
    /// Another part of the model of a layout's part, set clear of the
    /// others: the layout's name, the part's place in its list.
    DuplicatePart(String, usize),
    /// Take a part out of a layout, its model staying in the job: the
    /// layout's name, the part's place in its list.
    RemovePart(String, usize),
    AddBox,
    /// Add a model the job makes as a shape: a cylinder, a tube and so on.
    AddShape(Shape),
    AddSetup,
    DuplicateSetup(String),
    RemoveSetup(String),
    MoveSetup(String, isize),
    AddOperation(String, StrategySpec),
    DuplicateOperation(String, usize),
    RemoveOperation(String, usize),
    MoveOperation(String, usize, isize),
    /// Add a fixture to a setup, and select it.
    AddFixture(String, NewFixture),
    /// A fixture of a setup, by the setup's name and its.
    DuplicateFixture(String, String),
    RemoveFixture(String, String),
    /// An operation, by setup and place, moved or copied to a setup and
    /// place.
    CarryOperation {
        from: (String, usize),
        to: (String, usize),
        carry: Carry,
    },
    /// A stock, by layout and name, moved or copied to a layout, before its
    /// stock at that place or after its last.
    MoveStock {
        from: (String, String),
        to: (String, Option<usize>),
        carry: Carry,
    },
    /// A model laid in a layout, by layout and its place in the layout's
    /// list, moved or copied to a layout.
    MoveLaid {
        from: (String, usize),
        to: String,
        carry: Carry,
    },
    /// Place a layout in a setup: the setup's name, the layout's.
    PlaceLayout(String, String),
    /// A setup, a layout or one of the job's models to a place in its list.
    MoveSetupTo(String, usize),
    MoveLayoutTo(String, usize),
    MoveModelTo(String, usize),
    /// A drop refused, and why: said in the log.
    Refused(String),
    /// Turn an operation on or off.
    SetEnabled(String, usize, bool),
    RemoveModel(String),
    DuplicateModel(String),
    /// A stock of a layout, by the layout's name and its.
    DuplicateStock(String, String),
    RemoveStock(String, String),
    /// Cut a setup on a machine: the machine's name, the setup's.
    CutSetup(String, String),
    /// Take a setup off a machine, the setup staying in the job.
    UncutSetup(String, String),
    /// A new setup, on a machine.
    AddSetupTo(String),
    RemoveMachine(String),
    MoveMachine(String, isize),
}

/// How a status reads.
pub fn status_text(status: Status) -> &'static str {
    match status {
        Status::NotRun => "not generated",
        Status::Running => "generating",
        Status::Verified => "passed its checks",
        Status::Warnings => "passed its checks, with warnings",
        Status::Refused => "its checks failed, so its program would be refused",
        Status::Stale => "out of date, and generates again once editing settles",
        Status::Stopped => "stopped, and generates again when it changes",
        Status::Failed => "generating it failed, and it tries again when it changes",
    }
}

/// The colour of nothing to show yet: a status with no result, drawn as a
/// hairline would be.
fn none_yet() -> egui::Color32 {
    theme::egui_color(theme::border_strong())
}

/// What a setup's mark says on hover while the setup is out of date, and
/// what to do about it.
const STALE: &str = "Out of date: the setup has changed since it was generated. Generate it \
                     again from its menu; with Generate on in Settings, it does so by itself \
                     once editing settles.";

/// What an operation's mark says on hover while its setup is out of date.
const OP_STALE: &str = "Out of date: its setup has changed since it was generated. Generate \
                        the setup again from its menu; with Generate on in Settings, it does so \
                        by itself once editing settles.";

/// What was found, `said`, as a red or amber mark says it on hover: the
/// first, how many more, and that a click on the mark shows them all.
fn first_and_more(said: &[String]) -> String {
    match said {
        [] => "Click to see what the checks found.".into(),
        [one] => format!("{one}\nClick to see it in Checks."),
        [first, rest @ ..] => format!(
            "{first}\nand {} more.\nClick to see them all in Checks.",
            rest.len()
        ),
    }
}

/// What setup `name`'s mark, red or amber as its run for `machine` stands,
/// `status`, says on hover: the first of that run's failures where it was
/// refused, or of its warnings, each with where it is, and which machine it is
/// for where the setup shows another's; `None` for any other mark.
fn found_hover(
    d: &Document,
    name: &str,
    (machine, status): (Option<&str>, Status),
) -> Option<String> {
    let ran = d.setups.get(name)?.run_for(machine).ran?;
    // The one count the dock and the Checks window take theirs from.
    let look = ran.ran.to_look_at();
    let said: Vec<String> = match status {
        Status::Refused => look
            .failures
            .iter()
            .map(|(g, f)| format!("{}: {}", g.title, f.message))
            .collect(),
        Status::Warnings => look
            .warnings
            .iter()
            .map(camcraft_session::Warned::line)
            .collect(),
        _ => return None,
    };
    let said = first_and_more(&said);
    Some(match machine {
        Some(m) if d.shown_machine_of(name).as_deref() != machine => format!("On {m}. {said}"),
        _ => said,
    })
}

/// What operation `i` of setup `name`'s mark, amber with its warnings as
/// `status` is, says on hover: the first of them and how many more; `None`
/// for any other mark.
fn op_found_hover(d: &Document, name: &str, i: usize, status: OpStatus) -> Option<String> {
    if status != OpStatus::Warnings {
        return None;
    }
    let machine = d.shown_machine_of(name);
    let ran = d.setups.get(name)?.run_for(machine.as_deref()).ran?;
    let op = ran.ran.result.operations.get(ran.ran.result.place_of(i))?;
    Some(first_and_more(&op.warnings))
}

/// Where a setup stands, as a status dot: filled for a result, hollow for none or
/// one out of date; a spinner while it runs. Where its checks warned or
/// failed, it says on hover what they found first, `about`, and a click on
/// it opens them: whether it was clicked. Out of date, it says what to do.
fn status_dot(ui: &mut egui::Ui, status: Status, about: Option<&str>) -> bool {
    let (color, filled) = match status {
        Status::Running => {
            ui.add(egui::Spinner::new().size(10.0));
            return false;
        }
        Status::NotRun => (none_yet(), false),
        Status::Verified => (widgets::Level::Ok.color(), true),
        Status::Warnings => (widgets::Level::Warn.color(), true),
        Status::Stale | Status::Stopped => (widgets::Level::Warn.color(), false),
        Status::Refused => (widgets::Level::Err.color(), true),
        Status::Failed => (widgets::Level::Err.color(), false),
    };
    let dot = widgets::status_dot(ui, color, filled);
    let Some(about) = about.filter(|_| matches!(status, Status::Warnings | Status::Refused)) else {
        dot.on_hover_text(match status {
            Status::Stale => STALE,
            _ => status_text(status),
        });
        return false;
    };
    ui.interact(dot.rect, dot.id.with("checks"), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(about)
        .clicked()
}

/// Where an operation stands: a hollow green dot while it is generated, a
/// hollow dot while it waits or has not been made, a filled one
/// once made (amber with warnings), a hollow amber one once its setup has
/// changed since, a hollow red one where its run failed, and a dash while it
/// is turned off. With warnings, it says on hover the first of them,
/// `about`, and a click on it opens its setup's checks: whether it was
/// clicked.
fn op_marker(ui: &mut egui::Ui, status: OpStatus, about: Option<&str>) -> bool {
    let (color, filled, text) = match status {
        // How far it has got is its bar's, beside its name ([`worked_on`]).
        OpStatus::Running { .. } => (widgets::Level::Ok.color(), false, "being generated"),
        OpStatus::Disabled => {
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
            ui.painter().hline(
                rect.center().x - 3.0..=rect.center().x + 3.0,
                rect.center().y,
                egui::Stroke::new(1.5, none_yet()),
            );
            response.on_hover_text("turned off");
            return false;
        }
        OpStatus::NotRun => (none_yet(), false, "not generated"),
        OpStatus::Waiting => (
            theme::egui_color(theme::text_3()),
            false,
            "waiting for the operations before it",
        ),
        OpStatus::Failed => (widgets::Level::Err.color(), false, "generating it failed"),
        OpStatus::Done => (widgets::Level::Ok.color(), true, "generated"),
        OpStatus::Warnings => (
            widgets::Level::Warn.color(),
            true,
            "generated, with warnings",
        ),
        OpStatus::Stale => (widgets::Level::Warn.color(), false, OP_STALE),
    };
    let dot = widgets::status_dot(ui, color, filled);
    let Some(about) = about.filter(|_| status == OpStatus::Warnings) else {
        dot.on_hover_text(text);
        return false;
    };
    ui.interact(dot.rect, dot.id.with("checks"), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(about)
        .clicked()
}

/// For a setup not generating: for one to be generated that starts from a
/// setup not generated as it stands, which; or for one that starts from a
/// setup with nothing to generate, which.
fn stage_text(d: &Document, name: &str) -> Option<String> {
    if !matches!(d.status(name), Status::NotRun | Status::Stale) {
        return None;
    }
    if let Some(on) = d.starts_from_nothing(name) {
        return Some(nothing_to_generate(&on));
    }
    let machine = d.shown_machine_of(name);
    let (on, _) = d.waits_for_start(name, machine.as_deref())?;
    Some(format!("waits for '{on}'"))
}

/// The thin bar and what it says on the row of setup `name` while its run,
/// for the machine it is shown for, is in flight, or with `op` on the row
/// of that operation of it while it is worked on ([`progress::row_track`]):
/// how far it has got, or what it is doing where nothing yet measures it.
/// Where there is one, the row says nothing else of its run. The only place
/// a row of the tree shows generating.
fn worked_on(d: &Document, name: &str, op: Option<usize>) -> Option<Piece> {
    let machine = d.shown_machine_of(name);
    let bar = d.bar_of(name, machine.as_deref())?;
    let since = bar.since.map(widgets::elapsed).unwrap_or_default();
    match op {
        None => {
            let (share, text) = match bar.doing {
                Doing::Verifying => (Some(1.0), "verifying".to_string()),
                Doing::Checking => (Some(1.0), "checking".to_string()),
                _ => match bar.share() {
                    Some(share) => (Some(share), progress::percent(share)),
                    None => (None, "laying out".to_string()),
                },
            };
            let hover = format!("{} · {since}", progress::doing(&bar));
            Some(Piece::new(Rank::Bar(share, text)).hover(hover))
        }
        Some(i) => {
            let segment = bar.ops.iter().find(|s| s.index == i)?;
            let Part::Working { done, .. } = segment.part else {
                return None;
            };
            let hover = progress::part_text(segment.part);
            Some(Piece::new(Rank::Bar(Some(done), progress::percent(done))).hover(hover))
        }
    }
}

/// Row `r`, clicked or right-clicked, selects `selection`: a right-click
/// selects it before its menu acts, so the panel and the view are what the
/// menu's command is about ([decision 0093]).
///
/// [decision 0093]: ../../../docs/decisions/0093-what-is-shown.md
fn selects(r: &egui::Response, selection: Selection, edits: &RefCell<Vec<Edit>>) {
    if r.clicked() {
        let held = r.ctx.input(|i| i.modifiers);
        edits.borrow_mut().push(if held.command {
            Edit::SelectAlso(selection)
        } else if held.shift {
            Edit::SelectThrough(selection)
        } else {
            Edit::Select(selection)
        });
    } else if r.secondary_clicked() {
        edits.borrow_mut().push(Edit::SelectKeeping(selection));
    }
}

/// The edit a row's menu item makes: `alone` for the row alone, or `all`
/// where the row is one of several selected, which it then acts on all of
/// ([decision 0116]).
///
/// [decision 0116]: ../../../docs/decisions/0116-several-rows-selected.md
fn alone_or_all(d: &Document, row: &Selection, alone: impl FnOnce() -> Edit, all: Edit) -> Edit {
    if d.one_of_several(row) { all } else { alone() }
}

/// Whether the Delete key is pressed for the tree: not while a field has
/// the keyboard, which the key is the field's, nor while a menu is open or
/// a question waits on an answer.
fn delete_pressed(ctx: &egui::Context) -> bool {
    !camcraft_ui::field::pending::text_has_keyboard(ctx)
        && !egui::Popup::is_any_open(ctx)
        && ctx.memory(|m| m.top_modal_layer().is_none())
        && ctx.input(|i| i.modifiers.is_none() && i.key_pressed(egui::Key::Delete))
}

/// A section's heading, `name`, holding `count`, selecting `selection`: kept
/// under `salt` across frames, folded and opened by its twisty.
fn section<'a>(
    d: &Document,
    salt: &str,
    name: &str,
    (selection, count): (&Selection, usize),
) -> Row<'a> {
    let row = Row::new(Style::Section, egui::Id::new(("tree", salt, d.id)), name)
        .count(count)
        .branch();
    if SECTIONS_SELECT {
        row.selected(d.selection == *selection)
    } else {
        row.folds()
    }
}

/// Whether a section's heading selects the section, opening its panel, or
/// only folds, as a layout's Stocks and Models do.
const SECTIONS_SELECT: bool = true;

/// Section heading `r`, clicked or right-clicked, selects `selection`, where
/// a section's heading selects ([`SECTIONS_SELECT`]).
fn section_selects(r: &egui::Response, selection: Selection, edits: &RefCell<Vec<Edit>>) {
    if SECTIONS_SELECT {
        selects(r, selection, edits);
    }
}

/// The tree for `doc`, its variables' values shown in `m`, down to the foot
/// of `ui`, the machines a job can be cut on `libraries`': what it asks
/// the app to do.
pub fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    m: Measure,
    libraries: &Libraries<'_>,
) -> Vec<BrowserAction> {
    // Both halves of each branch add to these, so they are shared, not borrowed.
    let actions = RefCell::new(Vec::new());
    let edits = RefCell::new(Vec::new());
    let d: &Document = doc;
    // A row too long for a narrow tree is shortened, not let run past its
    // edge, where it would push the +'s out of sight.
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
    // The rows lie edge to edge, so the light of one meets the next's.
    ui.spacing_mut().item_spacing.y = 0.0;
    drag::begin(ui.ctx());
    look::begin(ui);
    // Where the tree is drawn and what of it is in sight, for the pictures'
    // checks that nothing in it lies over another.
    ui.data_mut(|d| {
        d.insert_temp(egui::Id::new("tree-ui"), ui.unique_id());
        d.insert_temp(egui::Id::new("tree-rect"), ui.clip_rect());
    });

    job(ui, d, (&edits, &actions));
    // First of the groups: everything below can read them.
    variables(ui, d, &edits, m);
    models(ui, d, &edits, &actions);
    layouts(ui, d, (&edits, &actions));
    setups(ui, d, (&edits, &actions), m);
    nc_programs(ui, d, (&edits, &actions), libraries);
    // The rest of the tree, empty, down to the foot of the column, or a row
    // and a half below the last where the rows scroll: clicked, the job
    // itself.
    let rest = egui::vec2(
        ui.available_width(),
        ui.available_height().clamp(BLANK, 4000.0),
    );
    // No hover text: over empty space it explains nothing, and it lay over
    // the Simulate switch under the tree.
    let (_, space) = ui.allocate_exact_size(rest, egui::Sense::click());
    if space.clicked() {
        edits.borrow_mut().push(Edit::Select(Selection::Job));
    }

    drag::end(ui);
    if delete_pressed(ui.ctx()) {
        edits.borrow_mut().push(Edit::DeleteSelected);
    }
    for edit in edits.into_inner() {
        apply(ui.ctx(), doc, edit);
    }
    actions.into_inner()
}

/// The job, the tree's title, above its sections, with no twisty: the job
/// is everything below it. Its unit is said at its right, and its panel is
/// where the unit is changed. Its menu saves the job and shows its file in
/// its folder.
fn job(
    ui: &mut egui::Ui,
    d: &Document,
    (edits, actions): (&RefCell<Vec<Edit>>, &RefCell<Vec<BrowserAction>>),
) {
    let unit = match d.job.unit {
        LengthUnit::Mm => "mm",
        LengthUnit::Inch => "in",
    };
    let drawn = look::row(
        ui,
        Row::new(Style::Title, egui::Id::new(("tree", "job", d.id)), "Job")
            .selected(d.selection == Selection::Job)
            .rank(
                Piece::new(Rank::Figure(unit.into()))
                    .hover("the job's unit, which you change on its panel"),
            ),
    );
    selects(&drawn.row, Selection::Job, edits);
    {
        let r = drawn.row.help(&topics::app::JOB);
        r.context_menu(|ui| {
            let save = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
            if ui
                .add(egui::Button::new("Save").shortcut_text(ui.ctx().format_shortcut(&save)))
                .clicked()
            {
                actions.borrow_mut().push(BrowserAction::Save);
                ui.close();
            }
            if ui
                .add_enabled(d.path.is_some(), egui::Button::new(file_manager::SHOW))
                .on_disabled_hover_text("not saved yet")
                .clicked()
            {
                actions.borrow_mut().push(BrowserAction::ShowJob);
                ui.close();
            }
            ui.separator();
            if ui
                .button("Log")
                .on_hover_text("what happened in this job")
                .clicked()
            {
                actions.borrow_mut().push(BrowserAction::ShowLog);
                ui.close();
            }
        });
    }
}

/// The least of the tree's empty space below its rows, where a click shows
/// the job: a row and a half.
const BLANK: f32 = 36.0;

/// The Variables group: each variable, what it comes to beside it in `m`, and
/// in red, with why on hovering, where it cannot be worked out.
fn variables(ui: &mut egui::Ui, d: &Document, edits: &RefCell<Vec<Edit>>, m: Measure) {
    let values = d.job.variable_values();
    let readings = d.job.variable_readings();
    let head = section(
        d,
        "variables",
        "Variables",
        (&Selection::Variables, values.len()),
    )
    .hover("names any number field can use in a formula")
    .adds(Adds::One(
        "Add variable",
        Box::new(|| edits.borrow_mut().push(Edit::AddVariable)),
    ));
    let id = head.id;
    let drawn = look::row(ui, head);
    section_selects(&drawn.row, Selection::Variables, edits);
    drawn.row.context_menu(|ui| {
        item(ui, "Add variable", edits, || Edit::AddVariable);
    });
    look::body(ui, id, drawn.line, |ui| {
        for (name, value) in &values {
            let selection = Selection::Variable(name.clone());
            let row = Row::new(
                Style::Item,
                egui::Id::new(("tree variable", d.id, name)),
                name,
            )
            .kind(Kind::Variable)
            .selected(d.is_selected(&selection));
            let row = match value {
                Err(why) => row
                    .look(Look::Fault)
                    .hover(why)
                    .rank(Piece::new(Rank::Words("cannot be worked out".into()))),
                Ok(a) => {
                    let reading = readings.get(name).copied();
                    let amount =
                        camcraft_ui::formulas::variable_amount_text(&d.job, reading, *a, m);
                    row.rank(Piece::new(Rank::Figure(amount)))
                }
            };
            let drawn = look::row(ui, row);
            selects(&drawn.row, selection.clone(), edits);
            drawn.row.context_menu(|ui| {
                item(ui, "Rename", edits, || Edit::RenameVariable(name.clone()));
                item(ui, "Delete", edits, || {
                    alone_or_all(
                        d,
                        &selection,
                        || Edit::DeleteVariable(name.clone()),
                        Edit::DeleteSelected,
                    )
                });
            });
        }
    });
}

/// How the row of `of` is drawn: at fault where a formula of its cannot be
/// worked out, and that reason, to hover over.
fn marked(d: &Document, of: &ExpressionOf) -> (Look, Option<String>) {
    match d.first_fault(of) {
        Some(why) => (Look::Fault, Some(why)),
        None => (Look::Plain, None),
    }
}

/// The Models group: each model, a spinner while it loads, and why not when it
/// failed.
fn models(
    ui: &mut egui::Ui,
    d: &Document,
    edits: &RefCell<Vec<Edit>>,
    actions: &RefCell<Vec<BrowserAction>>,
) {
    let adds = |ui: &mut egui::Ui| {
        item(ui, "Add models…", actions, || {
            BrowserAction::AddModels(ModelsFor::Job)
        });
        // The shapes the job makes, the box first.
        item(ui, "Add box", edits, || Edit::AddBox);
        for shape in Shape::ALL {
            item(ui, &format!("Add {}", shape.kind()), edits, || {
                Edit::AddShape(shape)
            });
        }
    };
    let head = section(
        d,
        "models",
        "Models",
        (&Selection::Models, d.job.models.len()),
    )
    .hover("the shapes the job's files hold, and the shapes it makes")
    .adds(Adds::Menu("add models or a shape", Box::new(adds)));
    let id = head.id;
    let drawn = look::row(ui, head);
    section_selects(&drawn.row, Selection::Models, edits);
    drawn.row.context_menu(adds);
    look::body(ui, id, drawn.line, |ui| {
        for (k, m) in d.job.models.iter().enumerate() {
            let line = {
                let slot = d.models.get(&m.name);
                let (look, fault) = marked(d, &ExpressionOf::Model(m.name.clone()));
                let look = match slot {
                    Some(ModelSlot::Failed { .. }) => Look::Fault,
                    _ => look,
                };
                let hover = match slot {
                    Some(ModelSlot::Failed { why, .. }) => why.clone(),
                    _ if fault.is_some() => fault.unwrap_or_default(),
                    _ if m.is_made() => {
                        format!("a {}, made in the job", m.shape.map_or("box", |s| s.kind()))
                    }
                    _ => match d.body_said(m) {
                        Some(body) => format!("{}, {body}", m.path),
                        None => m.path.clone(),
                    },
                };
                let selection = Selection::Model(m.name.clone());
                let mut row = Row::new(
                    Style::Item,
                    egui::Id::new(("tree model", d.id, &m.name)),
                    &m.name,
                )
                .kind(Kind::Model)
                .look(look)
                .hover(hover)
                .selected(d.is_selected(&selection));
                if let Some(ModelSlot::Loading(_)) = slot {
                    row = row.status(|ui| {
                        ui.add(egui::Spinner::new().size(10.0))
                            .on_hover_text("loading");
                        false
                    });
                }
                let drawn = look::row(ui, row);
                selects(&drawn.row, selection.clone(), edits);
                let r = drag::carry(
                    drawn.row,
                    drag::Dragged::Model(m.name.clone()),
                    m.name.clone(),
                );
                row_menu(&r, |ui| {
                    item(ui, "Duplicate", edits, || {
                        alone_or_all(
                            d,
                            &selection,
                            || Edit::DuplicateModel(m.name.clone()),
                            Edit::DuplicateSelected,
                        )
                    });
                    let layouts: Vec<&str> =
                        d.job.layouts.iter().map(|l| l.name.as_str()).collect();
                    to_menu(
                        ui,
                        "Lay in",
                        &layouts,
                        |l| {
                            let edit = Ok(Edit::AddPart((*l).to_string(), m.name.clone()));
                            ((*l).to_string(), edit)
                        },
                        edits,
                    );
                    up_down(
                        ui,
                        (k, d.job.models.len()),
                        |to| Edit::MoveModelTo(m.name.clone(), to),
                        edits,
                    );
                    // A box or a shape has no file to show or to find.
                    if !m.is_made() {
                        item(ui, file_manager::SHOW, actions, || {
                            BrowserAction::Show(m.name.clone())
                        });
                        item(ui, "Find it elsewhere…", actions, || {
                            BrowserAction::Locate(m.name.clone())
                        });
                    }
                    item(ui, "Delete", edits, || {
                        alone_or_all(
                            d,
                            &selection,
                            || Edit::RemoveModel(m.name.clone()),
                            Edit::DeleteSelected,
                        )
                    });
                });
                drawn.line
            };
            if let Some(edit) = drag::drop_on(ui, line, |what, after, _| {
                drag::onto_model(k, what, after, d)
            }) {
                edits.borrow_mut().push(edit);
            }
        }
    });
}

/// The Layouts group: each layout, with its groups of stocks and of models
/// ([`layout_groups`]), each model where the layout places it, a spinner
/// while it is placed, and why not when it failed.
fn layouts(
    ui: &mut egui::Ui,
    d: &Document,
    (edits, actions): (&RefCell<Vec<Edit>>, &RefCell<Vec<BrowserAction>>),
) {
    let head = section(
        d,
        "layouts",
        "Layouts",
        (&Selection::Layouts, d.job.layouts.len()),
    )
    .hover("stocks with models arranged on them. Select one to see it")
    .adds(Adds::One(
        "New layout",
        Box::new(|| edits.borrow_mut().push(Edit::AddLayout)),
    ));
    let id = head.id;
    let drawn = look::row(ui, head);
    section_selects(&drawn.row, Selection::Layouts, edits);
    drawn.row.context_menu(|ui| {
        item(ui, "New layout", edits, || Edit::AddLayout);
    });
    look::body(ui, id, drawn.line, |ui| {
        for (k, l) in d.job.layouts.iter().enumerate() {
            let selection = Selection::Layout(l.name.clone());
            let row = Row::new(
                Style::Item,
                egui::Id::new(("tree layout", d.id, &l.name)),
                &l.name,
            )
            .kind(Kind::Layout)
            .selected(d.is_selected(&selection))
            .branch();
            let id = row.id;
            let drawn = look::row(ui, row);
            selects(&drawn.row, selection, edits);
            let r = drag::carry(
                drawn.row,
                drag::Dragged::Layout(l.name.clone()),
                l.name.clone(),
            );
            row_menu(&r, |ui| layout_menu(ui, d, (k, l), (edits, actions)));
            if let Some(edit) = drag::drop_on(ui, drawn.line, |what, after, carry| {
                drag::onto_layout((&l.name, k), what, (after, carry), d)
            }) {
                edits.borrow_mut().push(edit);
            }
            look::body(ui, id, drawn.line, |ui| {
                layout_groups(ui, d, l, (edits, actions));
            });
        }
    });
}

/// Layout `l`'s two groups, Stocks and then Models, each with its + and
/// shown when it holds nothing, in one quiet line that says so. Each is a
/// heading that only folds: a click on it folds or opens it, selecting
/// nothing, there being nothing of the group's own to show; holding nothing,
/// only its + and its menu answer the pointer.
fn layout_groups(
    ui: &mut egui::Ui,
    d: &Document,
    l: &camcraft_job::Layout,
    (edits, actions): (&RefCell<Vec<Edit>>, &RefCell<Vec<BrowserAction>>),
) {
    let name = &l.name;
    let group = |salt: &str, title: &str, count: usize| {
        let row = Row::new(Style::Group, egui::Id::new((salt, d.id, name)), title)
            .depth(1)
            .count(count)
            .folds();
        if count > 0 { row.branch() } else { row }
    };
    let row = group("tree layout stocks", "Stocks", l.stocks.len())
        .hover("the stocks its models are cut from")
        .adds(Adds::One(
            "New stock",
            Box::new(|| edits.borrow_mut().push(Edit::AddStock(name.clone()))),
        ));
    let id = row.id;
    let drawn = look::row(ui, row);
    drawn
        .row
        .context_menu(|ui| item(ui, "New stock", edits, || Edit::AddStock(name.clone())));
    if let Some(edit) = drag::drop_on(ui, drawn.line, |what, _, carry| {
        drag::into_stocks(name, what, carry, d)
    }) {
        edits.borrow_mut().push(edit);
    }
    look::body(ui, id, drawn.line, |ui| {
        for (i, s) in l.stocks.iter().enumerate() {
            let line = stock_row(ui, d, (name, &s.name), edits);
            if let Some(edit) = drag::drop_on(ui, line, |what, after, carry| {
                drag::onto_stock((name, &s.name, i), what, (after, carry), d)
            }) {
                edits.borrow_mut().push(edit);
            }
        }
    });

    let row = group("tree layout models", "Models", l.parts.len())
        .hover("the models on its stocks. Select one to move it")
        .adds(Adds::Menu(
            "add a model",
            Box::new(|ui| model_adds(ui, d, l, (edits, actions))),
        ));
    let id = row.id;
    let drawn = look::row(ui, row);
    drawn
        .row
        .context_menu(|ui| model_adds(ui, d, l, (edits, actions)));
    if let Some(edit) = drag::drop_on(ui, drawn.line, |what, _, carry| {
        drag::into_models(name, what, carry, d)
    }) {
        edits.borrow_mut().push(edit);
    }
    look::body(ui, id, drawn.line, |ui| {
        for (i, p) in l.parts.iter().enumerate() {
            let line = part_row(ui, d, (l, i), p, edits);
            if let Some(edit) =
                drag::drop_on(ui, line, |what, _, _| drag::onto_laid((name, i), what))
            {
                edits.borrow_mut().push(edit);
            }
        }
    });
}

/// Layout `l`, `k` of the job's, its menu: a stock or a model added to it
/// ([`layout_adds`]), a copy of it, placing it in a setup and moving it up or
/// down, as dragging it does, and removing it, which says why not where a
/// setup holds no other.
fn layout_menu(
    ui: &mut egui::Ui,
    d: &Document,
    (k, l): (usize, &camcraft_job::Layout),
    (edits, actions): (&RefCell<Vec<Edit>>, &RefCell<Vec<BrowserAction>>),
) {
    let row = Selection::Layout(l.name.clone());
    layout_adds(ui, d, l, (edits, actions));
    ui.separator();
    item(ui, "Duplicate", edits, || {
        alone_or_all(
            d,
            &row,
            || Edit::DuplicateLayout(l.name.clone()),
            Edit::DuplicateSelected,
        )
    });
    let setups: Vec<&str> = d.job.setups.iter().map(|s| s.name.as_str()).collect();
    to_menu(
        ui,
        "Place in",
        &setups,
        |setup| {
            let edit = match d.place_refused(setup, &l.name) {
                Some(why) => Err(why),
                None => Ok(Edit::PlaceLayout((*setup).to_string(), l.name.clone())),
            };
            ((*setup).to_string(), edit)
        },
        edits,
    );
    up_down(
        ui,
        (k, d.job.layouts.len()),
        |to| Edit::MoveLayoutTo(l.name.clone(), to),
        edits,
    );
    // One of several is deleted with them, those that cannot be saying why.
    let several = d.one_of_several(&row);
    let kept = d.layout_kept(&l.name).filter(|_| !several);
    ui.add_enabled_ui(kept.is_none(), |ui| {
        let r = ui.button("Delete");
        if r.clicked() {
            edits.borrow_mut().push(if several {
                Edit::DeleteSelected
            } else {
                Edit::RemoveLayout(l.name.clone())
            });
            ui.close();
        }
        if let Some(why) = &kept {
            r.on_disabled_hover_text(why);
        }
    });
}

/// What can be added to layout `l`, in its menu: a new stock, or a model
/// ([`model_adds`]).
fn layout_adds(
    ui: &mut egui::Ui,
    d: &Document,
    l: &camcraft_job::Layout,
    (edits, actions): (&RefCell<Vec<Edit>>, &RefCell<Vec<BrowserAction>>),
) {
    item(ui, "New stock", edits, || Edit::AddStock(l.name.clone()));
    ui.menu_button("Add model", |ui| model_adds(ui, d, l, (edits, actions)));
}

/// What its Models group's + offers layout `l`, and its menu's *Add model*:
/// each of the job's models, laid where its file puts it, or, where it lays
/// it already, beside its others, or model files, which go into the layout,
/// chosen for them.
fn model_adds(
    ui: &mut egui::Ui,
    d: &Document,
    l: &camcraft_job::Layout,
    (edits, actions): (&RefCell<Vec<Edit>>, &RefCell<Vec<BrowserAction>>),
) {
    let models: Vec<&str> = d.job.models.iter().map(|m| m.name.as_str()).collect();
    for m in &models {
        item(ui, m, edits, || {
            Edit::AddPart(l.name.clone(), (*m).to_string())
        });
    }
    if models.is_empty() {
        ui.add_enabled(false, egui::Button::new("No model"))
            .on_disabled_hover_text("the job has no model yet");
    }
    ui.separator();
    if ui
        .button("Add model files…")
        .on_hover_text("adds them to the job and to this layout")
        .clicked()
    {
        // The files go into the layout in hand: this one, chosen for them.
        edits
            .borrow_mut()
            .push(Edit::Select(Selection::Layout(l.name.clone())));
        actions
            .borrow_mut()
            .push(BrowserAction::AddModels(ModelsFor::Job));
        ui.close();
    }
}

/// The row of stock `stock` of layout `layout`, carried to another
/// layout; its menu moves or copies it there too. Where it is, across the
/// tree.
fn stock_row(
    ui: &mut egui::Ui,
    d: &Document,
    (layout, stock): (&str, &str),
    edits: &RefCell<Vec<Edit>>,
) -> egui::Rect {
    {
        let of = ExpressionOf::Stock {
            layout: layout.to_string(),
            stock: stock.to_string(),
        };
        let (look, fault) = marked(d, &of);
        let selection = Selection::Stock(layout.to_string(), stock.to_string());
        let mut row = Row::new(
            Style::Item,
            egui::Id::new(("tree stock", d.id, layout, stock)),
            stock,
        )
        .depth(2)
        .kind(Kind::Stock)
        .look(look)
        .selected(d.is_selected(&selection));
        if let Some(why) = fault {
            row = row.hover(why);
        }
        let drawn = look::row(ui, row);
        selects(&drawn.row, selection.clone(), edits);
        let what = drag::Dragged::Stock(layout.to_string(), stock.to_string());
        let r = drag::carry(drawn.row, what, stock.to_string());
        row_menu(&r, |ui| {
            item(ui, "Duplicate", edits, || {
                alone_or_all(
                    d,
                    &selection,
                    || Edit::DuplicateStock(layout.to_string(), stock.to_string()),
                    Edit::DuplicateSelected,
                )
            });
            let others = other_layouts(d, layout);
            for (label, carry) in [("Move to", Carry::Move), ("Copy to", Carry::Copy)] {
                to_menu(
                    ui,
                    label,
                    &others,
                    |to| {
                        let edit = match d.stock_move_refused(layout, stock, to, carry) {
                            Some(why) => Err(why),
                            None => Ok(Edit::MoveStock {
                                from: (layout.to_string(), stock.to_string()),
                                to: ((*to).to_string(), None),
                                carry,
                            }),
                        };
                        ((*to).to_string(), edit)
                    },
                    edits,
                );
            }
            item(ui, "Delete", edits, || {
                alone_or_all(
                    d,
                    &selection,
                    || Edit::RemoveStock(layout.to_string(), stock.to_string()),
                    Edit::DeleteSelected,
                )
            });
        });
        drawn.line
    }
}

/// The job's layouts but `layout`, by name: where a stock or a model laid in
/// it may be moved or copied to.
fn other_layouts<'d>(d: &'d Document, layout: &str) -> Vec<&'d str> {
    d.job
        .layouts
        .iter()
        .map(|l| l.name.as_str())
        .filter(|l| *l != layout)
        .collect()
}

/// The row of the model `p` laid in layout `l` at `index` in its list:
/// its name, numbered where it is not the layout's first part of its model
/// (`bowl (2)`), and the sheet that lays it, where one does. Carried to
/// another layout; its menu moves or copies it there too, adds another of
/// it, or takes it out. Where it is, across the tree.
fn part_row(
    ui: &mut egui::Ui,
    d: &Document,
    (l, index): (&camcraft_job::Layout, usize),
    p: &camcraft_job::LayoutPart,
    edits: &RefCell<Vec<Edit>>,
) -> egui::Rect {
    {
        let layout = l.name.as_str();
        let label = crate::document::part_name(l, index, &p.model);
        let slot = d.part_slot(layout, index, p);
        let of = ExpressionOf::Part {
            layout: layout.to_string(),
            index,
            model: p.model.clone(),
        };
        let (look, fault) = marked(d, &of);
        let look = match slot {
            Some(ModelSlot::Failed { .. }) => Look::Fault,
            _ => look,
        };
        let hover = match slot {
            Some(ModelSlot::Failed { why, .. }) => why.clone(),
            _ => match fault {
                Some(why) => why,
                None => format!("model '{label}' in layout '{layout}'. Select it to move it there"),
            },
        };
        let selection = Selection::Part(layout.to_string(), index);
        let mut row = Row::new(
            Style::Item,
            egui::Id::new(("tree laid", d.id, layout, index)),
            &label,
        )
        .depth(2)
        .kind(Kind::Model)
        .look(look)
        .hover(hover)
        .selected(d.is_selected(&selection));
        match &p.sheet {
            Some(sheet) if p.copies > 1 => {
                row = row.rank(Piece::new(Rank::Words(format!("{} on {sheet}", p.copies))));
            }
            Some(sheet) => {
                row = row.rank(Piece::new(Rank::Words(format!("on {sheet}"))));
            }
            None if p.count() > 1 => {
                row = row.rank(Piece::new(Rank::Words(format!("{} copies", p.count()))));
            }
            None => {}
        }
        if let Some(ModelSlot::Loading(_)) = slot {
            row = row.status(|ui| {
                ui.add(egui::Spinner::new().size(10.0))
                    .on_hover_text("being placed");
                false
            });
        }
        let drawn = look::row(ui, row);
        selects(&drawn.row, selection.clone(), edits);
        let what = drag::Dragged::Laid(layout.to_string(), index);
        let r = drag::carry(drawn.row, what, label.clone());
        row_menu(&r, |ui| {
            let others = other_layouts(d, layout);
            for (label, carry) in [("Move to", Carry::Move), ("Copy to", Carry::Copy)] {
                to_menu(
                    ui,
                    label,
                    &others,
                    |to| {
                        let edit = match d.laid_move_refused(layout, index, to) {
                            Some(why) => Err(why),
                            None => Ok(Edit::MoveLaid {
                                from: (layout.to_string(), index),
                                to: (*to).to_string(),
                                carry,
                            }),
                        };
                        ((*to).to_string(), edit)
                    },
                    edits,
                );
            }
            item(ui, "Duplicate", edits, || {
                alone_or_all(
                    d,
                    &selection,
                    || Edit::DuplicatePart(layout.to_string(), index),
                    Edit::DuplicateSelected,
                )
            });
            item(ui, "Take out of layout", edits, || {
                alone_or_all(
                    d,
                    &selection,
                    || Edit::RemovePart(layout.to_string(), index),
                    Edit::DeleteSelected,
                )
            });
        });
        drawn.line
    }
}

/// The Setups group: each setup with its operations. Its menu adds a setup
/// and generates them all; a setup's own generates it, or stops it.
fn setups(
    ui: &mut egui::Ui,
    d: &Document,
    (edits, actions): (&RefCell<Vec<Edit>>, &RefCell<Vec<BrowserAction>>),
    m: Measure,
) {
    let head = section(
        d,
        "setups",
        "Setups",
        (&Selection::Setups, d.job.setups.len()),
    )
    .hover("each time the stock is clamped on the machine, and what is cut then")
    .adds(Adds::One(
        "New setup",
        Box::new(|| edits.borrow_mut().push(Edit::AddSetup)),
    ));
    let id = head.id;
    let drawn = look::row(ui, head);
    section_selects(&drawn.row, Selection::Setups, edits);
    drawn.row.context_menu(|ui| {
        item(ui, "New setup", edits, || Edit::AddSetup);
        ui.separator();
        if ui
            .button("Generate all again")
            .on_hover_text("generates every setup now, keeping toolpaths nothing has changed")
            .clicked()
        {
            actions.borrow_mut().push(BrowserAction::GenerateAll);
            ui.close();
        }
    });
    look::body(ui, id, drawn.line, |ui| {
        for (k, s) in d.job.setups.iter().enumerate() {
            setup(ui, d, (k, s), (edits, actions), m);
        }
    });
}

/// The layouts a setup's `places` hold, by name, each with how many of them
/// stand it where more than one does: *board ×2, lid*.
pub(crate) fn places_text(places: &[camcraft_job::LayoutPlace]) -> String {
    let mut each: Vec<(&str, usize)> = Vec::new();
    for p in places {
        match each.iter_mut().find(|(l, _)| *l == p.layout) {
            Some((_, n)) => *n += 1,
            None => each.push((&p.layout, 1)),
        }
    }
    each.iter()
        .map(|(l, n)| {
            if *n > 1 {
                format!("{l} ×{n}")
            } else {
                (*l).to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// One setup, `k` of the job's: where it stands and how far a run has got,
/// then its two groups, Operations and Fixtures ([`setup_groups`]). Its row
/// is carried to another place among the setups, and takes a setup, an
/// operation or a layout let go on it.
fn setup(
    ui: &mut egui::Ui,
    d: &Document,
    (k, s): (usize, &Setup),
    (edits, actions): (&RefCell<Vec<Edit>>, &RefCell<Vec<BrowserAction>>),
    m: Measure,
) {
    let name = s.name.clone();
    let selection = Selection::Setup(name.clone());
    // Its groups have the +'s, as a layout's do.
    let row = setup_row(d, s);
    let id = row.id;
    let drawn = look::row(ui, row);
    if drawn.status {
        actions.borrow_mut().push(BrowserAction::ShowChecks(
            selection.clone(),
            d.worst(&name).0,
        ));
    }
    // The + key on it presses its Operations' +, the setup opened to show
    // it: the press is kept until that row is drawn.
    let operations = egui::Id::new(("tree setup operations", d.id, &name));
    if look::plus_pressed(ui, &drawn.row, d.selection == selection) {
        look::open(ui.ctx(), id);
        look::open(ui.ctx(), operations);
        ui.data_mut(|m| m.insert_temp(operations.with("keyed"), true));
    }
    selects(&drawn.row, selection, edits);
    let r = drag::carry(drawn.row, drag::Dragged::Setup(name.clone()), name.clone());
    row_menu(&r, |ui| setup_menu(ui, d, &name, (edits, actions)));
    let count = s.operations.len();
    if let Some(edit) = drag::drop_on(ui, drawn.line, |what, after, carry| {
        drag::onto_setup((&name, k, count), what, (after, carry), d)
    }) {
        edits.borrow_mut().push(edit);
    }
    look::body(ui, id, drawn.line, |ui| {
        setup_groups(ui, d, (k, s), (edits, actions), m);
    });
}

/// Setup `s`'s two groups, `k` of the job's: Operations, then Fixtures, each
/// with its + and shown when it holds nothing, in one quiet line that says
/// *none*. Each is a heading that only folds, as a layout's groups are
/// ([`layout_groups`]). Operations takes an operation let go on it, to its
/// end, and each operation's row one let go before or after it.
fn setup_groups(
    ui: &mut egui::Ui,
    d: &Document,
    (k, s): (usize, &Setup),
    (edits, actions): (&RefCell<Vec<Edit>>, &RefCell<Vec<BrowserAction>>),
    m: Measure,
) {
    let name = &s.name;
    let group = |salt: &str, title: &str, count: usize| {
        let row = Row::new(Style::Group, egui::Id::new((salt, d.id, name)), title)
            .depth(1)
            .count(count)
            .folds();
        if count > 0 { row.branch() } else { row }
    };

    let count = s.operations.len();
    let add_operation = |ui: &mut egui::Ui| {
        operation_menus(ui, |strategy| {
            edits
                .borrow_mut()
                .push(Edit::AddOperation(name.clone(), strategy));
        });
    };
    let row = group("tree setup operations", "Operations", count);
    let keyed = ui
        .data_mut(|m| m.remove_temp::<bool>(row.id.with("keyed")))
        .unwrap_or(false);
    // Cut tool by tool, listed in the order they are cut (decision 0122);
    // dragging one still changes the order they are listed in.
    let order = d.cut_order(name);
    let grouped = order.iter().enumerate().any(|(p, &i)| p != i);
    let row = row
        .hover(if grouped {
            "what is cut in this setup, tool by tool, in the order it is cut. Drag one to \
             change the order they are listed in, which each tool's operations keep"
        } else {
            "what is cut in this setup, in order. Drag one to reorder it"
        })
        .adds(Adds::Menu("add an operation", Box::new(add_operation)))
        .keyed(keyed);
    let id = row.id;
    let drawn = look::row(ui, row);
    drawn.row.context_menu(add_operation);
    if let Some(edit) = drag::drop_on(ui, drawn.line, |what, _, carry| {
        matches!(what, drag::Dragged::Operation(..))
            .then(|| drag::onto_setup((name, k, count), what, (false, carry), d))
            .flatten()
    }) {
        edits.borrow_mut().push(edit);
    }
    look::body(ui, id, drawn.line, |ui| {
        let statuses = d.op_statuses(name);
        for (i, op) in order
            .iter()
            .filter_map(|&i| Some((i, s.operations.get(i)?)))
        {
            let status = statuses.get(i).copied().unwrap_or(OpStatus::NotRun);
            let time = op_time(d, name, i, status);
            let (line, checks) =
                operation_row(ui, d, (name, i, status, time), op, (edits, actions));
            if checks {
                actions.borrow_mut().push(BrowserAction::ShowChecks(
                    Selection::Operation(name.clone(), i),
                    None,
                ));
            }
            if let Some(edit) = drag::drop_on(ui, line, |what, after, carry| {
                drag::onto_operation((name, i), what, (after, carry), d)
            }) {
                edits.borrow_mut().push(edit);
            }
        }
    });

    let add_fixture = |ui: &mut egui::Ui| match crate::properties::add_fixture_menu(ui, d, m, name)
    {
        Some(FixtureAdd::New(new)) => {
            edits.borrow_mut().push(Edit::AddFixture(name.clone(), new));
            ui.close();
        }
        Some(FixtureAdd::FromFile) => {
            actions
                .borrow_mut()
                .push(BrowserAction::AddModels(ModelsFor::Fixtures(name.clone())));
            ui.close();
        }
        None => {}
    };
    let row = group("tree setup fixtures", "Fixtures", s.fixtures.len())
        .hover("the clamps, screws, vises and jigs on the table, which the tool keeps clear of")
        .adds(Adds::Menu("add a fixture", Box::new(add_fixture)));
    let id = row.id;
    let drawn = look::row(ui, row);
    drawn.row.context_menu(add_fixture);
    look::body(ui, id, drawn.line, |ui| {
        for f in &s.fixtures {
            fixture_row(ui, d, name, &f.name, edits);
        }
    });
}

/// Fixture `fixture` of setup `setup`'s row: clicked, it is selected and
/// shows on its setup's Fixtures tab. Its menu copies or removes it, as its
/// card does.
fn fixture_row(
    ui: &mut egui::Ui,
    d: &Document,
    setup: &str,
    fixture: &str,
    edits: &RefCell<Vec<Edit>>,
) {
    let selection = Selection::Fixture(setup.to_string(), fixture.to_string());
    let row = Row::new(
        Style::Item,
        egui::Id::new(("tree fixture", d.id, setup, fixture)),
        fixture,
    )
    .depth(2)
    .kind(Kind::Fixture)
    .selected(d.is_selected(&selection));
    let drawn = look::row(ui, row);
    selects(&drawn.row, selection.clone(), edits);
    row_menu(&drawn.row, |ui| {
        item(ui, "Duplicate", edits, || {
            alone_or_all(
                d,
                &selection,
                || Edit::DuplicateFixture(setup.to_string(), fixture.to_string()),
                Edit::DuplicateSelected,
            )
        });
        item(ui, "Delete", edits, || {
            alone_or_all(
                d,
                &selection,
                || Edit::RemoveFixture(setup.to_string(), fixture.to_string()),
                Edit::DeleteSelected,
            )
        });
    });
}

/// Whether setup `name`'s row is strong, its name in SemiBold: it is the
/// setup the view shows. None is while a layout or a model is shown,
/// whatever setup is in hand: the view's caption says what is shown.
fn strong(d: &Document, name: &str) -> bool {
    d.shown_setup() == Some(name)
}

/// Setup `s`'s row: its name, strong while the view shows it ([`strong`]);
/// in its second rank the layouts it cuts where the job has more than one,
/// which machine's run shows where it has more than one, and how far a run
/// has got or how long it machines for; its status, which opens its checks
/// where it warned or was refused.
fn setup_row<'a>(d: &Document, s: &Setup) -> Row<'a> {
    let name = s.name.as_str();
    let (look, fault) = marked(d, &ExpressionOf::Setup(name.to_string()));
    let look = if look == Look::Plain && strong(d, name) {
        Look::Shown
    } else {
        look
    };
    let selection = Selection::Setup(name.to_string());
    let mut row = Row::new(Style::Item, egui::Id::new(("tree setup", d.id, name)), name)
        .kind(Kind::Setup)
        .look(look)
        .selected(d.is_selected(&selection))
        .branch();
    if let Some(why) = fault {
        row = row.hover(why);
    }
    // What it cuts, where the job has more than one layout to cut: the
    // first to give way in a narrow tree.
    if d.job.layouts.len() > 1 && !s.places.is_empty() {
        let cuts = places_text(&s.places);
        row = row.rank(Piece::new(Rank::Layout(cuts.clone())).hover(format!("cuts {cuts}")));
    }
    // Which machine's run shows, where it is generated for more than one.
    if let Some(i) = d.setup_index(name)
        && d.job.machines_of(i).len() > 1
    {
        let shown = d.shown_machine(i).unwrap_or("no machine").to_string();
        row = row.rank(
            Piece::new(Rank::Words(format!("on {shown}")))
                .hover("the machine its run shown was generated for"),
        );
    }
    if let Some(bar) = worked_on(d, name, None) {
        row = row.rank(bar);
    } else if let Some(text) = stage_text(d, name) {
        row = row.rank(Piece::new(Rank::Words(text)));
    } else if let Some((t, hover)) = setup_time(d, name, d.status(name)) {
        row = row.rank(Piece::new(Rank::Figure(clock(t))).hover(hover));
    }
    let (machine, status) = d.worst(name);
    let about = found_hover(d, name, (machine.as_deref(), status));
    row.status(move |ui| status_dot(ui, status, about.as_deref()))
}

/// The NC programs group: each machine the job is cut on, and under it its
/// programs, one for each setup it cuts, and where each stands; or, where there
/// is no machine, a row to choose one from.
fn nc_programs(
    ui: &mut egui::Ui,
    d: &Document,
    (edits, actions): (&RefCell<Vec<Edit>>, &RefCell<Vec<BrowserAction>>),
    libraries: &Libraries<'_>,
) {
    let machines = |ui: &mut egui::Ui| {
        if let Some(choice) = machine_items(ui, &d.job, libraries) {
            actions.borrow_mut().push(BrowserAction::AddMachine(choice));
        }
    };
    let head = section(
        d,
        "programs",
        "NC programs",
        (&Selection::Programs, d.job.machines.len()),
    )
    .hover("the machines this job is cut on, and the programs each is given")
    .adds(Adds::Menu("add a machine", Box::new(machines)));
    let id = head.id;
    let drawn = look::row(ui, head);
    section_selects(&drawn.row, Selection::Programs, edits);
    drawn.row.context_menu(|ui| {
        ui.menu_button("Add a machine", machines);
        if !d.job.machines.is_empty() {
            item(ui, "Post all", actions, || BrowserAction::PostAll);
        }
    });
    look::body(ui, id, drawn.line, |ui| {
        if d.job.machines.is_empty() {
            let row = Row::new(
                Style::Item,
                egui::Id::new(("tree choose machine", d.id)),
                CHOOSE_A_MACHINE,
            )
            .kind(Kind::Machine)
            .hover("the machine this job is cut on, which you need before you can post");
            egui::Popup::menu(&look::row(ui, row).row).show(machines);
        }
        for m in &d.job.machines {
            machine_row(ui, d, m, (edits, actions), libraries);
        }
    });
}

/// Machine `m`'s row, and its programs' under it. Its + and its menu add a
/// setup to it; its menu changes it for another too.
fn machine_row(
    ui: &mut egui::Ui,
    d: &Document,
    m: &JobMachine,
    (edits, actions): (&RefCell<Vec<Edit>>, &RefCell<Vec<BrowserAction>>),
    libraries: &Libraries<'_>,
) {
    let selection = Selection::Machine(m.name.clone());
    let row = Row::new(
        Style::Item,
        egui::Id::new(("tree machine", d.id, &m.name)),
        &m.name,
    )
    .kind(Kind::Machine)
    .hover(format!("posts with {}", m.spec.post))
    .selected(d.is_selected(&selection))
    .adds(Adds::Menu(
        "add a setup to this machine",
        Box::new(|ui| setups_to_add(ui, d, m, edits)),
    ))
    .branch();
    let id = row.id;
    let drawn = look::row(ui, row);
    selects(&drawn.row, selection, edits);
    row_menu(&drawn.row, |ui| {
        ui.menu_button("Add a setup", |ui| setups_to_add(ui, d, m, edits));
        ui.menu_button(CHANGE_MACHINE, |ui| {
            if let Some(choice) = machine_items(ui, &d.job, libraries) {
                let change = BrowserAction::ChangeMachine(m.name.clone(), choice);
                actions.borrow_mut().push(change);
            }
        });
        ui.separator();
        machine_menu(ui, d, &m.name, edits);
    });
    look::body(ui, id, drawn.line, |ui| {
        for of in m.each() {
            program_row(ui, d, of, (edits, actions));
        }
        if m.programs.is_empty() {
            look::row(
                ui,
                Row::new(
                    Style::Note,
                    egui::Id::new(("tree machine none", d.id, &m.name)),
                    "no setups yet. Add one with +",
                )
                .depth(1),
            );
        }
    });
}

/// Program `of`'s row under its machine, called by the file it writes, which
/// tells it from the setup itself: clicked, it is selected and its panel says
/// how the machine cuts the setup, and its dot where it stands. Its menu posts
/// it, shows its folder, goes to the setup itself or takes it off the machine.
fn program_row(
    ui: &mut egui::Ui,
    d: &Document,
    of: ProgramOf<'_>,
    (edits, actions): (&RefCell<Vec<Edit>>, &RefCell<Vec<BrowserAction>>),
) {
    let (machine, setup) = (of.machine.name.as_str(), of.program.setup.as_str());
    let program: ProgramId = (machine.to_string(), setup.to_string());
    let state = d.program_state(&program);
    let (label, files) = d.label_of(of);
    let mut about = format!("setup '{setup}' on {machine}");
    if files.len() > 1 {
        about.push_str(", which writes:");
        for f in &files {
            about.push('\n');
            about.push_str(f);
        }
    }
    let selection = Selection::Program(machine.to_string(), setup.to_string());
    let row = Row::new(
        Style::Item,
        egui::Id::new(("tree program", d.id, machine, setup)),
        &label,
    )
    .hover(about)
    .depth(1)
    .kind(Kind::NcProgram)
    .selected(d.is_selected(&selection))
    .rank(
        Piece::new(Rank::Figure(format!("G{}", of.program.wcs)))
            .hover("the work offset it is written at"),
    )
    .status(move |ui| {
        program_dot(ui, &state);
        false
    });
    let drawn = look::row(ui, row);
    selects(&drawn.row, selection.clone(), edits);
    row_menu(&drawn.row, |ui| {
        let why_not = d.program_blocker(&program);
        if ui
            .add_enabled(why_not.is_none(), egui::Button::new("Post"))
            .on_hover_text("Writes this program into its folder.")
            .on_disabled_hover_text(why_not.unwrap_or_default())
            .clicked()
        {
            actions
                .borrow_mut()
                .push(BrowserAction::Post(program.clone()));
            ui.close();
        }
        let why_not = d.gcode_blocker(&program);
        if ui
            .add_enabled(why_not.is_none(), egui::Button::new(VIEW_GCODE))
            .on_hover_text(VIEW_GCODE_SAID)
            .on_disabled_hover_text(why_not.unwrap_or_default())
            .clicked()
        {
            actions
                .borrow_mut()
                .push(BrowserAction::ShowGcode(program.clone()));
            ui.close();
        }
        item(ui, file_manager::SHOW, actions, || {
            BrowserAction::ShowFolder(program.clone())
        });
        ui.separator();
        item(ui, "Go to the setup", edits, || {
            Edit::Select(Selection::Setup(setup.to_string()))
        });
        ui.separator();
        item(ui, "Remove from this machine", edits, || {
            alone_or_all(
                d,
                &selection,
                || Edit::UncutSetup(machine.to_string(), setup.to_string()),
                Edit::DeleteSelected,
            )
        });
    });
}

/// What machine `m`'s + adds: each setup of the job it does not cut yet, or a
/// new one.
fn setups_to_add(ui: &mut egui::Ui, d: &Document, m: &JobMachine, edits: &RefCell<Vec<Edit>>) {
    let mut any = false;
    for s in d.job.setups.iter().filter(|s| !m.cuts(&s.name)) {
        any = true;
        item(ui, &s.name, edits, || {
            Edit::CutSetup(m.name.clone(), s.name.clone())
        });
    }
    if any {
        ui.separator();
    }
    item(ui, "New setup", edits, || Edit::AddSetupTo(m.name.clone()));
}

/// What a machine's menu ends with: move it, or take it out of the job. It
/// stays in the machine library.
fn machine_menu(ui: &mut egui::Ui, d: &Document, name: &str, edits: &RefCell<Vec<Edit>>) {
    let row = Selection::Machine(name.to_string());
    item(ui, "Move up", edits, || {
        Edit::MoveMachine(name.to_string(), -1)
    });
    item(ui, "Move down", edits, || {
        Edit::MoveMachine(name.to_string(), 1)
    });
    ui.separator();
    item(ui, "Remove from this job", edits, || {
        alone_or_all(
            d,
            &row,
            || Edit::RemoveMachine(name.to_string()),
            Edit::DeleteSelected,
        )
    });
}

/// Setup `name`'s machining time, once its last run is made whole and
/// stands, `status`, shown in the tree, and what it is, for its hover.
fn setup_time(d: &Document, name: &str, status: Status) -> Option<(f64, String)> {
    let whole = matches!(
        status,
        Status::Verified | Status::Warnings | Status::Refused
    );
    let scene = &d.setups.get(name)?.ran.as_ref()?.scene;
    whole.then(|| (scene.total_time(), scene.time_hover(scene.asked_time())))
}

/// Operation `i` of setup `name`'s machining time, where it is made and
/// stands, `status`, and what it is, for its hover.
fn op_time(d: &Document, name: &str, i: usize, status: OpStatus) -> Option<(f64, String)> {
    if !matches!(status, OpStatus::Done | OpStatus::Warnings) {
        return None;
    }
    let state = d.setups.get(name)?;
    let scene = &state.ran.as_ref()?.scene;
    let i = state.place_of(i);
    let asked = scene.ops.get(i).and_then(|o| o.asked);
    Some((scene.op_time(i)?, scene.time_hover(asked)))
}

/// Operation `i` of setup `name`, `op`: its picture, its family's; its place
/// and name; in its second rank a tag when it is untested, a warning when
/// it has no tool, and its machining time, `time`, once it is made; where it
/// stands, `status`, in the status's column; and its menu. It drags to a new
/// place, and has the playhead's mark at its left while the playhead is in
/// it ([`playhead_in`]). Returns where its row is, and whether its mark was
/// clicked to open its setup's checks.
fn operation_row(
    ui: &mut egui::Ui,
    d: &Document,
    (name, i, status, time): (&str, usize, OpStatus, Option<(f64, String)>),
    op: &Operation,
    (edits, actions): (&RefCell<Vec<Edit>>, &RefCell<Vec<BrowserAction>>),
) -> (egui::Rect, bool) {
    let tool = op.tool.as_deref().unwrap_or("no tool");
    // Numbered in the order it is cut, which grouping by tool may change
    // (decision 0122).
    let number = d.cut_order(name).iter().position(|&k| k == i).unwrap_or(i);
    let text = format!("{}. {}", number + 1, op.name);
    // Turned off: quiet and struck through. A formula of its that cannot be
    // worked out: red, and why on hovering.
    let of = ExpressionOf::Operation {
        setup: name.to_string(),
        index: i,
    };
    let (look, fault) = marked(d, &of);
    let look = if op.enabled { look } else { Look::Off };
    let hover = match fault {
        Some(why) => format!("{tool} · {why}"),
        None => format!("{tool} · drag to reorder"),
    };
    let selection = Selection::Operation(name.to_string(), i);
    let mut row = Row::new(
        Style::Item,
        egui::Id::new(("tree operation", d.id, name, i)),
        &op.name,
    )
    .depth(2)
    .number(number + 1)
    .kind(Kind::of(&op.strategy))
    .look(look)
    .hover(hover)
    .selected(d.is_selected(&selection))
    .playhead(playhead_in(d, name) == Some(i));
    if !op.strategy.reviewed() {
        row = row.rank(Piece::new(Rank::Pill(UNTESTED_TAG.into())).hover(untested_hover()));
    }
    // Kept by the setup located on its pins (decision 0125).
    if let Some(located) = &op.locates {
        row = row.rank(Piece::new(Rank::Pill("pins".into())).hover(format!(
            "bores the holes for the pins '{located}' is located on"
        )));
    }
    if op.tool.is_none() {
        row =
            row.rank(Piece::new(Rank::Warn("no tool".into())).hover("choose a tool in its panel"));
    }
    if let Some(bar) = worked_on(d, name, Some(i)) {
        row = row.rank(bar);
    } else if let Some((t, hover)) = time {
        row = row.rank(Piece::new(Rank::Figure(clock(t))).hover(hover));
    }
    let about = op_found_hover(d, name, i, status);
    let row = row.status(move |ui| op_marker(ui, status, about.as_deref()));
    let drawn = look::row(ui, row);
    selects(&drawn.row, selection, edits);
    let r = drag::carry(
        drawn.row,
        drag::Dragged::Operation(name.to_string(), i),
        text,
    );
    row_menu(&r, |ui| {
        operation_menu(ui, d, (name, i), op, (edits, actions))
    });
    (drawn.line, drawn.status)
}

/// The operation of setup `name` whose row has the playhead's mark: the one
/// the playhead stands in ([`Document::playhead_operation`]), while Simulate
/// is on, the view shows the setup and it is simulated. Playing moves the
/// mark, never the selection.
fn playhead_in(d: &Document, name: &str) -> Option<usize> {
    let simulated = d.simulating()
        && d.shown_setup() == Some(name)
        && d.setups
            .get(name)
            .is_some_and(|s| crate::document::playing_back(s, true));
    simulated.then(|| d.playhead_operation(name)).flatten()
}

/// An operation's menu: turn it off or on, duplicate, move or delete it,
/// move or copy it to another setup, as dragging it there does, and write a
/// program that resumes its setup at it ([`resume_item`]).
fn operation_menu(
    ui: &mut egui::Ui,
    d: &Document,
    (name, i): (&str, usize),
    op: &Operation,
    (edits, actions): (&RefCell<Vec<Edit>>, &RefCell<Vec<BrowserAction>>),
) {
    let row = Selection::Operation(name.to_string(), i);
    let label = if op.enabled { "Turn off" } else { "Turn on" };
    if ui
        .button(label)
        .on_hover_text(
            "a turned-off operation stays in the job, \
             but is not generated, cut or posted",
        )
        .clicked()
    {
        edits.borrow_mut().push(alone_or_all(
            d,
            &row,
            || Edit::SetEnabled(name.to_string(), i, !op.enabled),
            Edit::EnableSelected(!op.enabled),
        ));
        ui.close();
    }
    ui.separator();
    let refused = d.operation_carry_refused((name, i), name, Carry::Copy);
    ui.add_enabled_ui(refused.is_none(), |ui| {
        let r = ui.button("Duplicate");
        if r.clicked() {
            edits.borrow_mut().push(alone_or_all(
                d,
                &row,
                || Edit::DuplicateOperation(name.to_string(), i),
                Edit::DuplicateSelected,
            ));
            ui.close();
        }
        if let Some(why) = refused {
            r.on_disabled_hover_text(why);
        }
    });
    item(ui, "Move up", edits, || {
        Edit::MoveOperation(name.to_string(), i, -1)
    });
    item(ui, "Move down", edits, || {
        Edit::MoveOperation(name.to_string(), i, 1)
    });
    let others: Vec<(String, usize)> = d
        .job
        .setups
        .iter()
        .filter(|s| s.name != name)
        .map(|s| (s.name.clone(), s.operations.len()))
        .collect();
    for (label, carry) in [("Move to", Carry::Move), ("Copy to", Carry::Copy)] {
        to_menu(
            ui,
            label,
            &others,
            |(setup, count)| {
                let edit = Edit::CarryOperation {
                    from: (name.to_string(), i),
                    to: (setup.clone(), *count),
                    carry,
                };
                let refused = d.operation_carry_refused((name, i), setup, carry);
                (setup.clone(), refused.map_or(Ok(edit), Err))
            },
            edits,
        );
    }
    item(ui, "Delete", edits, || {
        alone_or_all(
            d,
            &row,
            || Edit::RemoveOperation(name.to_string(), i),
            Edit::DeleteSelected,
        )
    });
    ui.separator();
    resume_item(ui, d, (name, i), actions);
}

/// *Resume from here…* on operation `i` of setup `name`: a program that
/// starts at the operation and does the rest of its setup's program, for
/// the machine the dock shows the run of ([decision 0124]). Only where the
/// setup has been generated and the operation made a path in it.
///
/// [decision 0124]: ../../../docs/decisions/0124-resuming-a-program.md
fn resume_item(
    ui: &mut egui::Ui,
    d: &Document,
    (name, i): (&str, usize),
    actions: &RefCell<Vec<BrowserAction>>,
) {
    let made = d
        .setups
        .get(name)
        .and_then(|s| s.ran.as_ref())
        .and_then(|r| r.ran.result.operations.get(r.ran.result.place_of(i)))
        .is_some_and(|op| op.made.has_paths());
    let hover = if made {
        "Write a program that starts at this operation and does the rest of the setup's \
         program, for the machine the dock shows. Use it to finish a job that was stopped."
    } else {
        "Generate the setup first: this operation has no path to resume at yet."
    };
    let pressed = ui
        .add_enabled(made, egui::Button::new("Resume from here…"))
        .on_hover_text(hover)
        .on_disabled_hover_text(hover)
        .clicked();
    if pressed {
        // Counted in the order cut, which grouping by tool may change
        // (decision 0122).
        let place = d.setups.get(name).map_or(i, |s| s.place_of(i));
        actions
            .borrow_mut()
            .push(BrowserAction::Resume(name.to_string(), place));
        ui.close();
    }
}

/// Stop generating setup `name`, from its menu, while it is generated; or
/// generate it again, as it stands.
fn generate_item(
    ui: &mut egui::Ui,
    doc: &Document,
    name: &str,
    actions: &RefCell<Vec<BrowserAction>>,
) {
    if doc.status(name) == Status::Running {
        if ui
            .button("Stop generating")
            .on_hover_text(
                "what it has made is kept, and it generates again when the setup changes",
            )
            .clicked()
        {
            actions
                .borrow_mut()
                .push(BrowserAction::Stop(name.to_string()));
            ui.close();
        }
        return;
    }
    let why_not = doc.cannot_generate(name, None);
    if ui
        .add_enabled(why_not.is_none(), egui::Button::new("Generate again"))
        .on_hover_text(format!(
            "generates setup '{name}' now, keeping toolpaths nothing has changed"
        ))
        .on_disabled_hover_text(why_not.unwrap_or_default())
        .clicked()
    {
        actions
            .borrow_mut()
            .push(BrowserAction::Generate(name.to_string()));
        ui.close();
    }
}

/// A strategy's name, as the menu that adds an operation of it and the panel of
/// one read it. A job file names it [`StrategySpec::name`]'s way.
pub fn strategy_label(s: &StrategySpec) -> &'static str {
    match s {
        StrategySpec::Parallel { .. } => "Parallel",
        StrategySpec::Scallop { .. } => "Scallop",
        StrategySpec::Spiral3d { .. } => "3D spiral",
        StrategySpec::GrainFinish { .. } => camcraft_job::GRAIN_FINISH_SHOWN,
        StrategySpec::Contour { .. } => "Contour",
        StrategySpec::Ramp { .. } => "Ramp",
        StrategySpec::Pencil { .. } => "Pencil",
        StrategySpec::Project { .. } => "Project",
        StrategySpec::Morph { .. } => "Morph",
        StrategySpec::Flat { .. } => "Flat",
        StrategySpec::Spiral { .. } => "Spiral",
        StrategySpec::Radial { .. } => "Radial",
        StrategySpec::MorphedSpiral { .. } => "Morphed spiral",
        StrategySpec::PocketClearing { .. } => "Pocket clearing",
        StrategySpec::Adaptive { .. } => "Adaptive clearing",
        StrategySpec::Profile { .. } => "2D profile",
        StrategySpec::Pocket { .. } => "2D pocket",
        StrategySpec::Face { .. } => "Face",
        StrategySpec::Drill { .. } => "Drill",
        StrategySpec::Bore { .. } => "Bore",
        StrategySpec::Circular { .. } => "Circular",
        StrategySpec::Thread { .. } => "Thread",
        StrategySpec::Slot { .. } => "Slot",
        StrategySpec::Trace { .. } => "Trace",
        StrategySpec::Chamfer2d { .. } => "2D chamfer",
        StrategySpec::Engrave { .. } => "Engrave",
        StrategySpec::Adaptive2d { .. } => "2D adaptive clearing",
    }
}

/// A kind of operation to add: its name in the menu and what a new one starts
/// from.
pub type NewOperation = (&'static str, StrategySpec);

/// The groups of operations to add, each by its name, in sections.
pub type OperationGroups = [(&'static str, Vec<Vec<NewOperation>>); 3];

/// The kinds of operation there are to add, in groups: 2D, 3D and drilling.
/// Each group is sections with a line between, 3D's roughing above its
/// finishing. Each starts as a job file that gives none of its strategy's
/// parameters has it, found by the name the file gives it, read once.
pub fn operation_groups() -> OperationGroups {
    static GROUPS: std::sync::LazyLock<OperationGroups> =
        std::sync::LazyLock::new(read_operation_groups);
    GROUPS.clone()
}

/// [`operation_groups`], each read from its name.
fn read_operation_groups() -> OperationGroups {
    let section = |names: &[&str]| -> Vec<NewOperation> {
        names
            .iter()
            .filter_map(|name| StrategySpec::named(name))
            .map(|s| (strategy_label(&s), s))
            .collect()
    };
    [
        (
            "2D",
            vec![section(&[
                "face",
                "adaptive-2d",
                "pocket",
                "profile",
                "slot",
                "trace",
                "thread",
                "bore",
                "circular",
                "engrave",
                "chamfer-2d",
            ])],
        ),
        (
            "3D",
            vec![
                section(&["adaptive", "pocket-clearing"]),
                section(&[
                    "parallel",
                    "scallop",
                    "3d-spiral",
                    camcraft_job::GRAIN_FINISH,
                    "contour",
                    "ramp",
                    "flat",
                    "pencil",
                    "project",
                    "morph",
                    "spiral",
                    "radial",
                    "morphed-spiral",
                ]),
            ],
        ),
        ("Drilling", vec![section(&["drill"])]),
    ]
}

/// The group the menus that add operations end with: every operation not
/// reviewed yet ([`StrategySpec::reviewed`]), so untested.
pub const UNTESTED_GROUP: &str = "Untested";

/// What an untested operation's row in the tree says after its name.
pub const UNTESTED_TAG: &str = "untested";

/// What to do with an untested operation's program, as each place that marks
/// one says.
const CHECK_UNTESTED: &str = "check its program with extra care";

/// What the Untested group and an untested operation's tag say under the
/// pointer.
pub fn untested_hover() -> String {
    format!("not gone over closely yet, so {CHECK_UNTESTED}")
}

/// What an untested operation's own tab says of it.
pub fn untested_note() -> String {
    format!(
        "This operation is untested. It has not been gone over closely yet, so {CHECK_UNTESTED}."
    )
}

/// [`operation_groups`]' operations that `keep` keeps, in their groups,
/// sections and order; a section or group left with none is left out. The
/// reviewed ([`StrategySpec::reviewed`]) are the menus' own groups, the rest
/// the Untested group's ([`UNTESTED_GROUP`]), under the name of the group
/// each comes from.
pub fn menu_items(
    keep: impl Fn(&StrategySpec) -> bool,
) -> Vec<(&'static str, Vec<Vec<NewOperation>>)> {
    operation_groups()
        .into_iter()
        .map(|(group, sections)| {
            let sections: Vec<Vec<NewOperation>> = sections
                .into_iter()
                .map(|section| section.into_iter().filter(|(_, s)| keep(s)).collect())
                .filter(|section: &Vec<NewOperation>| !section.is_empty())
                .collect();
            (group, sections)
        })
        .filter(|(_, sections)| !sections.is_empty())
        .collect()
}

/// A submenu for each group of operations, then the Untested one, `add`
/// called with what the one picked starts from. A setup's Operations + and
/// its right-click menu both show them.
pub fn operation_menus(ui: &mut egui::Ui, mut add: impl FnMut(StrategySpec)) {
    let mut button = |ui: &mut egui::Ui, (label, strategy): NewOperation| {
        if ui.button(label).clicked() {
            add(strategy);
            ui.close();
        }
    };
    for (group, sections) in menu_items(StrategySpec::reviewed) {
        ui.menu_button(group, |ui| {
            for (i, section) in sections.into_iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                for op in section {
                    button(ui, op);
                }
            }
        });
    }
    let untested = menu_items(|s| !s.reviewed());
    if untested.is_empty() {
        return;
    }
    ui.separator();
    ui.menu_button(UNTESTED_GROUP, |ui| {
        for (g, (group, sections)) in untested.into_iter().enumerate() {
            if g > 0 {
                ui.separator();
            }
            // Which group each came from, quieter than what it heads.
            ui.label(hint_text(group).size(theme::TEXT_SM));
            for (i, section) in sections.into_iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                for op in section {
                    button(ui, op);
                }
            }
        }
    })
    .response
    .on_hover_text(untested_hover());
}

fn setup_menu(
    ui: &mut egui::Ui,
    doc: &Document,
    name: &str,
    (edits, actions): (&RefCell<Vec<Edit>>, &RefCell<Vec<BrowserAction>>),
) {
    generate_item(ui, doc, name, actions);
    if ui
        .button("Checks")
        .on_hover_text("what its checks found, at each move")
        .clicked()
    {
        actions.borrow_mut().push(BrowserAction::ShowChecks(
            Selection::Setup(name.to_string()),
            None,
        ));
        ui.close();
    }
    ui.separator();
    operation_menus(ui, |strategy| {
        edits
            .borrow_mut()
            .push(Edit::AddOperation(name.to_string(), strategy));
    });
    ui.separator();
    let row = Selection::Setup(name.to_string());
    item(ui, "Duplicate", edits, || {
        alone_or_all(
            doc,
            &row,
            || Edit::DuplicateSetup(name.to_string()),
            Edit::DuplicateSelected,
        )
    });
    item(ui, "Move up", edits, || {
        Edit::MoveSetup(name.to_string(), -1)
    });
    item(ui, "Move down", edits, || {
        Edit::MoveSetup(name.to_string(), 1)
    });
    item(ui, "Delete", edits, || {
        alone_or_all(
            doc,
            &row,
            || Edit::RemoveSetup(name.to_string()),
            Edit::DeleteSelected,
        )
    });
}

fn apply(ctx: &egui::Context, doc: &mut Document, edit: Edit) {
    match edit {
        Edit::Select(s) => doc.select_alone(s),
        Edit::SelectAlso(s) => doc.select_also(s),
        Edit::SelectThrough(s) => doc.select_through(s),
        Edit::SelectKeeping(s) => doc.select_keeping(s),
        Edit::DeleteSelected => doc.delete_selected(),
        Edit::DuplicateSelected => doc.duplicate_selected(),
        Edit::EnableSelected(on) => doc.enable_selected(on),
        Edit::AddVariable => {
            doc.add_variable();
        }
        Edit::RenameVariable(n) => {
            doc.select(Selection::Variable(n.clone()));
            crate::properties::rename_variable_next(ctx, &n);
        }
        Edit::DeleteVariable(n) => {
            doc.ask_delete_variable(&n);
        }
        Edit::AddStock(l) => {
            doc.add_stock(&l);
        }
        Edit::AddLayout => {
            doc.add_layout();
        }
        Edit::DuplicateLayout(l) => {
            doc.duplicate_layout(&l);
        }
        Edit::RemoveLayout(l) => {
            if let Err(why) = doc.remove_layout(&l) {
                doc.note(Level::Warn, format!("Layout '{l}' was not deleted: {why}."));
            }
        }
        Edit::AddPart(l, m) => {
            doc.add_part(&l, &m);
        }
        Edit::DuplicatePart(l, i) => {
            if doc.duplicate_part(&l, i).is_none() {
                doc.note(Level::Warn, crate::document::not_duplicated(&l));
            }
        }
        Edit::RemovePart(l, i) => {
            doc.remove_part(&l, i);
        }
        Edit::AddBox => {
            doc.add_box();
        }
        Edit::AddShape(shape) => {
            doc.add_shape(shape);
        }
        Edit::DuplicateModel(n) => {
            doc.duplicate_model(&n);
        }
        Edit::DuplicateStock(l, n) => {
            doc.duplicate_stock(&l, &n);
        }
        Edit::AddSetup => {
            doc.add_setup();
        }
        Edit::DuplicateSetup(n) => {
            doc.duplicate_setup(&n);
        }
        Edit::RemoveSetup(n) => {
            doc.remove_setup(&n);
        }
        Edit::MoveSetup(n, by) => {
            doc.move_setup(&n, by);
        }
        Edit::AddOperation(s, strategy) => {
            doc.add_operation(&s, strategy);
        }
        Edit::DuplicateOperation(s, i) => {
            doc.duplicate_operation(&s, i);
        }
        Edit::RemoveOperation(s, i) => {
            doc.remove_operation(&s, i);
        }
        Edit::MoveOperation(s, i, by) => {
            doc.move_operation(&s, i, by);
        }
        Edit::SetEnabled(s, i, on) => {
            doc.set_enabled(&s, i, on);
        }
        Edit::AddFixture(s, new) => {
            doc.add_fixture(&s, &new);
        }
        Edit::CutSetup(o, s) => {
            doc.cut_setup(&o, &s, true);
            doc.select(Selection::Program(o, s));
        }
        Edit::UncutSetup(o, s) => doc.cut_setup(&o, &s, false),
        Edit::AddSetupTo(o) => doc.add_setup_to(&o),
        Edit::DuplicateFixture(s, f) => {
            if let Some(copy) = doc.duplicate_fixture(&s, &f) {
                doc.select(Selection::Fixture(s, copy));
            }
        }
        Edit::RemoveFixture(s, f) => {
            doc.remove_fixture(&s, &f);
        }
        Edit::CarryOperation { from, to, carry } => {
            doc.carry_operation((&from.0, from.1), (&to.0, to.1), carry);
        }
        Edit::MoveStock { from, to, carry } => {
            if let Err(why) = doc.move_stock((&from.0, &from.1), (&to.0, to.1), carry) {
                doc.note(Level::Warn, format!("Stock '{}' stayed: {why}.", from.1));
            }
        }
        Edit::MoveLaid { from, to, carry } => {
            let name = doc.part_name(&from.0, from.1).unwrap_or_default();
            if let Err(why) = doc.move_laid((&from.0, from.1), &to, carry) {
                doc.note(Level::Warn, format!("Model '{name}' stayed: {why}."));
            }
        }
        Edit::PlaceLayout(setup, layout) => {
            if let Err(why) = doc.place_layout(&setup, &layout) {
                doc.note(
                    Level::Warn,
                    format!("Layout '{layout}' was not placed in setup '{setup}': {why}."),
                );
            }
        }
        Edit::MoveSetupTo(n, to) => {
            doc.move_setup_to(&n, to);
        }
        Edit::MoveLayoutTo(n, to) => {
            doc.move_layout_to(&n, to);
        }
        Edit::MoveModelTo(n, to) => {
            doc.move_model_to(&n, to);
        }
        Edit::Refused(why) => {
            doc.note(Level::Warn, format!("Nothing moved: {why}."));
        }
        Edit::RemoveModel(n) => {
            doc.remove_model(&n);
        }
        Edit::RemoveStock(l, n) => {
            doc.remove_stock(&l, &n);
        }
        Edit::RemoveMachine(n) => {
            doc.remove_machine(&n);
        }
        Edit::MoveMachine(n, by) => {
            doc.move_machine(&n, by);
        }
    }
}

/// `draw` as a test's harness runs it, in the app's fonts: the first frame
/// sets the design system, as the app does when it starts, and draws
/// nothing; `draw` draws every frame after. The tree names a weight of its
/// own for the setup shown, which egui's fonts alone do not have.
#[cfg(all(test, feature = "ui-snapshots"))]
fn themed<S>(mut draw: impl FnMut(&mut egui::Ui, &mut S)) -> impl FnMut(&mut egui::Ui, &mut S) {
    let mut fonts = false;
    move |ui, state| {
        if fonts {
            draw(ui, state);
        } else {
            theme::apply(ui.ctx());
            ui.ctx().request_repaint();
            fonts = true;
        }
    }
}

/// Every status a row of the tree shows, each on a row of its own drawn as
/// the tree draws it and named by what it says on hovering: a setup's, an
/// operation's and a program's. For the picture of them all at once.
#[cfg(all(test, feature = "ui-snapshots"))]
pub(crate) fn every_status(ui: &mut egui::Ui) {
    use crate::document::{OpWork, ProgramState};

    ui.spacing_mut().item_spacing.y = 0.0;
    look::begin(ui);
    let heading = |ui: &mut egui::Ui, name: &str| {
        look::row(
            ui,
            Row::new(Style::Section, egui::Id::new(("every status", name)), name),
        );
    };
    heading(ui, "Setups");
    for status in [
        Status::NotRun,
        Status::Running,
        Status::Verified,
        Status::Warnings,
        Status::Refused,
        Status::Stale,
        Status::Stopped,
        Status::Failed,
    ] {
        let text = status_text(status);
        let mut row = Row::new(Style::Item, egui::Id::new(("every setup", text)), text)
            .kind(Kind::Setup)
            .status(move |ui| status_dot(ui, status, None));
        if status == Status::Running {
            row = row.rank(Piece::new(Rank::Bar(Some(0.4), progress::percent(0.4))));
        }
        look::row(ui, row);
    }
    heading(ui, "Operations");
    let running = OpStatus::Running {
        since: std::time::Instant::now(),
        work: OpWork::Cutting,
        done: 0.6,
    };
    for (n, (status, text)) in [
        (OpStatus::NotRun, "not generated"),
        (OpStatus::Waiting, "waiting"),
        (running, "being generated"),
        (OpStatus::Done, "generated"),
        (OpStatus::Warnings, "with warnings"),
        (OpStatus::Stale, "out of date"),
        (OpStatus::Failed, "failed"),
        (OpStatus::Disabled, "turned off"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut row = Row::new(Style::Item, egui::Id::new(("every operation", text)), text)
            .depth(1)
            .number(n + 1)
            .kind(Kind::Clearing)
            .status(move |ui| op_marker(ui, status, None));
        if matches!(status, OpStatus::Running { .. }) {
            row = row.rank(Piece::new(Rank::Bar(Some(0.6), progress::percent(0.6))));
        }
        if status == OpStatus::Disabled {
            row = row.look(Look::Off);
        }
        look::row(ui, row);
    }
    heading(ui, "NC programs");
    for (state, text) in [
        (ProgramState::Writing, "being written"),
        (ProgramState::NotPosted, "not posted yet"),
        (ProgramState::Current, "posted, still current"),
        (
            ProgramState::OutOfDate("the job changed".into()),
            "out of date",
        ),
        (
            ProgramState::NotKnown("a model loading".into()),
            "not known yet",
        ),
        (
            ProgramState::NotOnDisk("the program top.nc is not in its folder".into()),
            "not on disk",
        ),
        (
            ProgramState::ChangedOnDisk("the program top.nc is not the one this job wrote".into()),
            "changed on disk",
        ),
    ] {
        look::row(
            ui,
            Row::new(Style::Item, egui::Id::new(("every program", text)), text)
                .kind(Kind::NcProgram)
                .status(move |ui| {
                    program_dot(ui, &state);
                    false
                }),
        );
    }
}

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests_plus;

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests_look;

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests_rows;

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests_drag;

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used)]
mod tests_several;

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    fn names(doc: &Document) -> Vec<String> {
        doc.job.setups[0]
            .operations
            .iter()
            .map(|o| o.name.clone())
            .collect()
    }

    /// The groups offer the operations reviewed, in 2D and 3D, and there is
    /// no Drilling group, which has none; the rest are under Untested, each
    /// under the name of its group, by its plain name, and added as the
    /// others are.
    #[test]
    fn the_untested_operations_are_offered_in_a_group_of_their_own() {
        let mut h = Harness::new_ui_state(
            |ui, added: &mut Vec<StrategySpec>| {
                operation_menus(ui, |s| added.push(s));
            },
            Vec::new(),
        );
        h.run();
        assert!(h.query_by_label("2D").is_some(), "facing is reviewed");
        assert!(h.query_by_label("Drilling").is_none());
        h.get_by_label("3D").click();
        h.run();
        for label in ["Adaptive clearing", "3D spiral", "Contour"] {
            assert!(h.query_by_label(label).is_some(), "{label}");
        }
        assert!(h.query_by_label("Parallel").is_none());
        h.key_press(egui::Key::Escape);
        h.run();
        h.get_by_label(UNTESTED_GROUP).click();
        h.run();
        // Each group's name over its own, beside the group itself.
        assert_eq!(h.get_all_by_label("2D").count(), 2);
        assert_eq!(h.get_all_by_label("3D").count(), 2);
        assert!(h.query_by_label("Drilling").is_some());
        // The reviewed are not there again.
        assert!(h.query_by_label("Adaptive clearing").is_none());
        h.get_by_label("Parallel").click();
        h.run();
        assert_eq!(h.state().last().map(StrategySpec::name), Some("parallel"));
    }

    /// Under Layouts, each layout, and under it its groups, Stocks and then
    /// Models, each holding its own, untagged; a click on a model laid
    /// selects it in its layout, on a group folds it, selecting nothing, and on
    /// the layout the layout, which the view then shows.
    #[test]
    fn the_layouts_group_holds_each_layouts_stocks_and_models() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/rail-jig.camcraft");
        let job = camcraft_session::read_job(&path).unwrap();
        let doc = Document::opened(1, Some(path), job);
        let mut h = Harness::new_ui_state(
            themed(|ui, doc: &mut Document| {
                show(ui, doc, Measure::Metric, &crate::test_jobs::no_libraries());
            }),
            doc,
        );
        h.run();
        let top = |h: &Harness<'_, Document>, label: &str| -> Vec<f32> {
            let mut at: Vec<f32> = h.get_all_by_label(label).map(|n| n.rect().top()).collect();
            at.sort_by(f32::total_cmp);
            at
        };
        let layouts = top(&h, "Layouts")[0];
        // The layout and its stock, both "block", under Layouts, the stock in
        // its layout's Stocks; the model laid in its layout's Models, the
        // job's Models group above them all.
        let blocks = top(&h, "block");
        assert_eq!(blocks.len(), 2, "{blocks:?}");
        let stocks = top(&h, "Stocks");
        let models = top(&h, "Models");
        assert_eq!((stocks.len(), models.len()), (1, 2));
        let sleds = top(&h, "sled_base");
        assert_eq!(sleds.len(), 2, "{sleds:?}");
        assert!(models[0] < sleds[0] && sleds[0] < layouts);
        assert!(layouts < blocks[0] && blocks[0] < stocks[0] && stocks[0] < blocks[1]);
        assert!(blocks[1] < models[1] && models[1] < sleds[1]);
        assert!(
            h.query_by_label("stock").is_none() && h.query_by_label("model").is_none(),
            "the groups say what each row is"
        );
        // A click on a group folds it, and selects nothing: the selection
        // stays where it was. A second opens it again.
        let before = h.state().selection.clone();
        h.get_by_label("Stocks").click();
        h.run();
        h.run();
        assert_eq!(h.state().selection, before, "a group is not selected");
        assert_eq!(top(&h, "block").len(), 1, "its stock folded away");
        h.get_by_label("Stocks").click();
        h.run();
        h.run();
        assert_eq!(top(&h, "block").len(), 2, "open again");
        h.state_mut().select(Selection::Job);

        let part = h
            .get_all_by_label("sled_base")
            .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
            .unwrap();
        part.click();
        h.run();
        assert_eq!(h.state().selection, Selection::Part("block".into(), 0));
        let layout = h
            .get_all_by_label("block")
            .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
            .unwrap();
        layout.click();
        h.run();
        assert_eq!(h.state().selection, Selection::Layout("block".into()));
        assert_eq!(h.state().active.as_deref(), Some("top"));
    }

    /// Dragging an operation's row onto the top half of another's puts it
    /// before that one, and letting go anywhere else leaves the order alone.
    #[test]
    fn an_operation_is_dragged_to_a_new_place() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/rail-jig.camcraft");
        let job = camcraft_session::read_job(&path).unwrap();
        let mut doc = Document::opened(1, Some(path), job);
        doc.duplicate_operation("top", 1);
        assert_eq!(names(&doc), ["rough", "finish", "finish copy"]);
        let mut h = Harness::new_ui_state(
            themed(|ui, doc: &mut Document| {
                show(ui, doc, Measure::Metric, &crate::test_jobs::no_libraries());
            }),
            doc,
        );
        h.run();

        let drag = |h: &mut Harness<'_, Document>, from: egui::Pos2, to: egui::Pos2| {
            h.hover_at(from);
            h.run();
            h.drag_at(from);
            h.run();
            for step in 1..=6 {
                h.hover_at(from.lerp(to, step as f32 / 6.0));
                h.run();
            }
            // Let go where it is, without the pointer leaving.
            h.input_mut().events.push(egui::Event::PointerButton {
                pos: to,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            });
            h.run();
        };

        let from = h.get_by_label("3. finish copy").rect().center();
        let onto = h.get_by_label("1. rough").rect();
        drag(&mut h, from, egui::pos2(onto.center().x, onto.top() + 2.0));
        assert_eq!(names(h.state()), ["finish copy", "rough", "finish"]);

        // Dropped on the model, nothing moves.
        let from = h.get_by_label("1. finish copy").rect().center();
        let away = h
            .get_all_by_label("sled_base")
            .next()
            .unwrap()
            .rect()
            .center();
        drag(&mut h, from, away);
        assert_eq!(names(h.state()), ["finish copy", "rough", "finish"]);
        // Onto another setup's row: to the end of that setup.
        h.state_mut().duplicate_setup("top").unwrap();
        h.run();
        let from = h
            .get_all_by_label("2. rough")
            .next()
            .unwrap()
            .rect()
            .center();
        // The setup's row, not its program's below.
        let onto = h
            .get_all_by_label("top copy")
            .next()
            .unwrap()
            .rect()
            .center();
        drag(&mut h, from, onto);
        let other: Vec<&str> = h.state().job.setups[1]
            .operations
            .iter()
            .map(|o| o.name.as_str())
            .collect();
        assert_eq!(names(h.state()), ["finish copy", "finish"]);
        assert_eq!(other, ["finish copy", "rough", "finish", "rough 2"]);
    }
}

/// A menu item that, clicked, asks for what `then` makes and closes the menu.
fn item<T>(ui: &mut egui::Ui, label: &str, queue: &RefCell<Vec<T>>, then: impl FnOnce() -> T) {
    if ui.button(label).clicked() {
        queue.borrow_mut().push(then());
        ui.close();
    }
}

/// Row `r`'s menu, `items`: opened by a right-click, at the pointer, or by
/// Shift+F10 while the row holds the keyboard, under the row; gone through
/// with the arrows and Enter either way.
fn row_menu(r: &egui::Response, items: impl FnOnce(&mut egui::Ui)) {
    let ctx = &r.ctx;
    let id = egui::Popup::default_response_id(r);
    let by_key = id.with("by key");
    if r.has_focus() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::F10)) {
        egui::Popup::open_id(ctx, id);
        ctx.data_mut(|d| {
            d.insert_temp(by_key, true);
            d.insert_temp(by_key.with("opening"), true);
        });
    }
    let keyed = egui::Popup::is_id_open(ctx, id)
        && ctx.data(|d| d.get_temp::<bool>(by_key)).unwrap_or(false);
    if keyed {
        egui::Popup::menu(r).show(|ui| {
            keys_into(ui, by_key);
            items(ui);
        });
    } else {
        keys_gone(ctx, by_key);
        egui::Popup::context_menu(r).show(items);
    }
}

/// A menu opened by a key, its flags kept under `keys`: `keys.with
/// ("opening")` set as it opens, the keyboard handed into it once it shows,
/// and `keys.with("held")` while it has been. It takes the keyboard: its
/// first item that can be chosen holds it, the one after a mark at its top
/// given the keyboard and passing it on. Not while the menu is first
/// measured, unseen, when its items take no keyboard. Then the up and down
/// arrows go through its items in order, as in any menu, rather than to
/// whatever is nearest on the screen, which may be a row of the tree under
/// it.
///
/// Only egui's memory of the keyboard is read, never a widget's response:
/// working one out for a field typed into elsewhere would take the keyboard
/// from it before it could keep what is typed.
fn keys_into(ui: &mut egui::Ui, keys: egui::Id) {
    let (opening, held) = (keys.with("opening"), keys.with("held"));
    let first = ui.data(|d| d.get_temp::<bool>(opening)).unwrap_or(false);
    if first && !ui.is_sizing_pass() {
        let mark = keys.with("mark");
        ui.memory_mut(|m| {
            m.request_focus(mark);
            m.move_focus(egui::FocusDirection::Next);
        });
        let at = egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO);
        ui.interact(at, mark, egui::Sense::focusable_noninteractive());
        ui.data_mut(|d| {
            d.remove::<bool>(opening);
            d.insert_temp(held, true);
        });
    }
    if !ui.data(|d| d.get_temp::<bool>(held)).unwrap_or(false) {
        return;
    }
    let ctx = ui.ctx();
    let pressed = |key| ctx.input(|i| i.modifiers.is_none() && i.key_pressed(key));
    if pressed(egui::Key::ArrowDown) {
        ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::Next));
    } else if pressed(egui::Key::ArrowUp) {
        ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::Previous));
    }
}

/// A submenu called `label` of `targets`, the places a row's command moves
/// or copies it to, as dragging it there does: each an item named as
/// `each` says, making its edit, or greyed with why not. Greyed itself where
/// there is nowhere to put it.
fn to_menu<T>(
    ui: &mut egui::Ui,
    label: &str,
    targets: &[T],
    each: impl Fn(&T) -> (String, Result<Edit, String>),
    edits: &RefCell<Vec<Edit>>,
) {
    // Opened by Enter, its first place holds the keyboard.
    let keys = egui::Id::new(("to menu opened by a key", label));
    ui.add_enabled_ui(!targets.is_empty(), |ui| {
        let shown = ui.menu_button(label, |ui| {
            keys_into(ui, keys);
            for t in targets {
                let (name, edit) = each(t);
                match edit {
                    Ok(edit) => {
                        if ui.button(&name).clicked() {
                            edits.borrow_mut().push(edit);
                            ui.close();
                        }
                    }
                    Err(why) => {
                        ui.add_enabled(false, egui::Button::new(&name))
                            .on_disabled_hover_text(why);
                    }
                }
            }
        });
        if shown.inner.is_none() {
            keys_gone(ui.ctx(), keys);
        }
        let r = shown
            .response
            .on_disabled_hover_text("there is nowhere else to put it");
        if r.clicked() && r.has_focus() {
            ui.data_mut(|d| d.insert_temp(keys.with("opening"), true));
        }
    });
}

/// A menu whose flags are kept under `keys` ([`keys_into`]) is closed, or
/// opened by the pointer: the keyboard is not in it.
fn keys_gone(ctx: &egui::Context, keys: egui::Id) {
    ctx.data_mut(|d| {
        d.remove::<bool>(keys);
        d.remove::<bool>(keys.with("held"));
    });
}

/// Items to move the row at `index` of a list of `len` up or down it, each
/// greyed at its end of the list, making the edit `to` makes of the place it
/// goes to.
fn up_down(
    ui: &mut egui::Ui,
    (index, len): (usize, usize),
    to: impl Fn(usize) -> Edit,
    edits: &RefCell<Vec<Edit>>,
) {
    for (label, by) in [("Move up", -1_isize), ("Move down", 1)] {
        let at = index.checked_add_signed(by).filter(|t| *t < len);
        if ui
            .add_enabled(at.is_some(), egui::Button::new(label))
            .clicked()
            && let Some(at) = at
        {
            edits.borrow_mut().push(to(at));
            ui.close();
        }
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod menu_tests {
    use super::*;

    /// The menu offers every strategy there is, each once: one misnamed in
    /// [`operation_groups`] would drop out of it without a word.
    #[test]
    fn every_strategy_is_offered_once() {
        let mut names: Vec<&str> = operation_groups()
            .into_iter()
            .flat_map(|(_, sections)| sections.into_iter().flatten())
            .map(|(label, s)| {
                assert_eq!(label, strategy_label(&s));
                s.name()
            })
            .collect();
        let offered = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), offered, "one is offered twice: {names:?}");
        assert_eq!(offered, 27, "{names:?}");
    }

    /// The groups offer exactly the strategies reviewed
    /// ([`StrategySpec::reviewed`]): facing, adaptive clearing, the 3D spiral,
    /// the grain finish and contour today. The Untested group offers every
    /// other, each once, under the group it comes from, in that group's
    /// sections and order.
    #[test]
    fn the_reviewed_are_in_their_groups_and_the_rest_under_untested() {
        let offered: Vec<&str> = menu_items(StrategySpec::reviewed)
            .into_iter()
            .flat_map(|(_, sections)| sections.into_iter().flatten())
            .map(|(_, s)| s.name())
            .collect();
        assert_eq!(
            offered,
            [
                "face",
                "adaptive",
                "3d-spiral",
                camcraft_job::GRAIN_FINISH,
                "contour"
            ]
        );
        assert!(
            offered
                .iter()
                .all(|n| StrategySpec::named(n).is_some_and(|s| s.reviewed()))
        );
        // 2D has facing; 3D has its roughing and its finishing; Drilling,
        // with none reviewed, is not there.
        let groups: Vec<(&str, usize)> = menu_items(StrategySpec::reviewed)
            .into_iter()
            .map(|(g, s)| (g, s.len()))
            .collect();
        assert_eq!(groups, [("2D", 1), ("3D", 2)]);
        let untested = menu_items(|s| !s.reviewed());
        let shape: Vec<(&str, Vec<usize>)> = untested
            .iter()
            .map(|(g, s)| (*g, s.iter().map(Vec::len).collect()))
            .collect();
        assert_eq!(
            shape,
            [("2D", vec![10]), ("3D", vec![1, 10]), ("Drilling", vec![1])]
        );
        let under_untested: Vec<&str> = untested
            .into_iter()
            .flat_map(|(_, sections)| sections.into_iter().flatten())
            .map(|(_, s)| s.name())
            .collect();
        let the_rest: Vec<&str> = operation_groups()
            .into_iter()
            .flat_map(|(_, sections)| sections.into_iter().flatten())
            .filter(|(_, s)| !s.reviewed())
            .map(|(_, s)| s.name())
            .collect();
        assert_eq!(under_untested, the_rest);
        assert_eq!(offered.len() + under_untested.len(), 27);
    }
}
