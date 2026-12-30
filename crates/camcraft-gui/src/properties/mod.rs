//! The properties of whatever is selected in the job's tree, edited in place.
//!
//! Every field writes straight into the job. Nothing here runs anything: a change
//! takes out of the setup's last run the operation it changes and every one after
//! it, and Generate runs them again, from the setup's right-click menu or, for an
//! operation alone, from the button the app keeps under its panel. Lengths and
//! feeds are shown in the chosen units and kept in millimetres.
//!
//! The panel edits. What the tree already shows (the setups' operations, where
//! each stands) and what its right-click menus already do (add, remove) is not
//! repeated here. A setup and an operation put their fields on tabs, as the tool
//! library does, so each shows a short form rather than one long scroll.
//!
//! A property filled by picking in the view (a setup's models, stocks and work
//! zero, an operation's faces or edges) has a button that asks the app to arm the
//! view for it ([`crate::picking::slots`]), and lists what is picked as the engine
//! will find it, so a pick that is gone says so here first.

mod fixtures;
mod material;
mod model_actions;
mod operation;
mod output;
mod parts;
mod program_tools;
mod setup;
mod sheet;
mod stock;
mod tabs;
mod variables;
mod work_zero;

pub(crate) use fixtures::{FixtureAdd, add_menu as add_fixture_menu};
pub use operation::{HeightPlanes, OperationTab, show_tab_of};
pub use output::output_dot;
pub(crate) use parts::size_text;
/// Where a sheet's chosen part is kept: the snapshots choose one.
#[cfg(all(test, feature = "ui-snapshots"))]
pub(crate) use sheet::chosen_id;
pub use variables::rename_next as rename_variable_next;

use camcraft_job::LengthUnit;
use camcraft_job::limits;
use eframe::egui;

use crate::document::{Document, Level, Selection, UnitRefused};
use crate::machines::choice::{CHOOSE_A_MACHINE, MachineChoice, machine_items};
use crate::picking::slots::{PickList, Shown, Slot};
use crate::tools::drawing::kind_name;
use camcraft_session::library::follow::Libraries;
use camcraft_ui::field;
use camcraft_ui::field::choice;
use camcraft_ui::form::Form;
use camcraft_ui::help::topics::app;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::typed;
use camcraft_ui::widgets::{self, Icon, Size, Variant, form, hint};

/// Something the panel asks the app to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropAction {
    /// Pick model files to add, for what they are for: the job, a setup's
    /// models or its fixtures.
    AddModels(crate::document::ModelsFor),
    /// Find model `name`'s file.
    Locate(String),
    /// Pick the folder NC program `name` writes its programs into.
    OutputFolder(String),
    /// Write NC program `name`'s programs.
    PostOutput(String),
    /// Write every NC program's programs.
    PostAll,
    /// Show NC program `name`'s folder in the system's file manager.
    ShowOutputFolder(String),
    /// Pick a tool for operation `index` of setup `setup`.
    PickTool(String, usize),
    /// Replace the job's tool `tool` in the operations that use it: with the
    /// tool library's of id `with`, or, for none, one to be picked, the tools
    /// shown under their numbers on the job's machine `machine`.
    ReplaceTool {
        /// The tool to replace.
        tool: String,
        /// The machine whose numbers the picker shows.
        machine: Option<String>,
        /// The tool to use instead, where that is known.
        with: Option<String>,
    },
    /// Put NC program `0` on machine `1`, or, for none, add one on it.
    UseMachine(Option<String>, MachineChoice),
    /// Open the machine library, where a machine is made.
    OpenMachines,
    /// Open the machine library on the job's machine `name`.
    ShowMachine(String),
    /// Open the tool library on the job's tool `name`.
    ShowTool(String),
    /// Fill `slot` by picking in the view.
    Arm(Slot),
    /// Stop picking.
    Disarm,
    /// Row `i` of a list of picked faces or edges is under the pointer.
    HoverRow(PickList, usize),
    /// Open the job's log, or close it.
    ToggleLog,
    /// Open the checks of the setup showing, or close them.
    ToggleChecks,
}

/// Which of the app's windows the panel opens are open, lit on its buttons
/// while they are.
#[derive(Debug, Clone, Copy, Default)]
pub struct Open {
    /// The log.
    pub log: bool,
    /// The checks.
    pub checks: bool,
}

/// What the panel needs to know of picking in the view.
#[derive(Clone, Copy, Default)]
pub struct ViewPicks<'a> {
    /// The slot being filled, if any.
    pub armed: Option<&'a Slot>,
    /// What the selection's picks are, as the engine finds them.
    pub shown: Option<&'a Shown>,
}

/// What the panel asks of the app, and what it shows that the view follows.
#[derive(Debug, Default)]
pub struct Panel {
    /// What to do, in order.
    pub actions: Vec<PropAction>,
    /// The tab of the selected operation showing, when an operation is selected.
    pub operation_tab: Option<OperationTab>,
    /// The model whose every copy the view lights: a sheet's part under the
    /// pointer in its panel, or chosen there.
    pub lit: Option<String>,
    /// The fixture of the setup showing that the view lights: the one whose
    /// card is under the pointer, or holds the field being edited.
    pub fixture: Option<String>,
}

/// The panel for `doc`'s selection; its tools and machines follow
/// `libraries`, from which an NC program's machine is chosen too; `open`
/// lights the buttons of the windows it opens.
pub fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    m: Measure,
    picks: ViewPicks<'_>,
    libraries: &Libraries<'_>,
    open: Open,
) -> Panel {
    let mut actions = Vec::new();
    let mut operation_tab = None;
    let mut lit = None;
    let mut fixture = None;
    // Deleting a variable formulas read waits on an answer.
    variables::asking(ui.ctx(), doc);
    // Several rows selected: the panel is the lead's, and one quiet line
    // above it says how many ([decision 0116]).
    //
    // [decision 0116]: ../../../../docs/decisions/0116-several-rows-selected.md
    if let Some(said) = doc.several_said() {
        hint(ui, &said);
        ui.add_space(theme::SPACE_2);
    }
    match doc.selection.clone() {
        Selection::Job => job(ui, doc, m, open.log, &mut actions),
        Selection::Variables => variables::show(ui, doc, m, None),
        Selection::Variable(name) => variables::show(ui, doc, m, Some(&name)),
        Selection::Models => group(
            ui,
            "Models",
            "",
            doc.job
                .models
                .is_empty()
                .then_some((Icon::Upload, "No models yet", "Add models…")),
            || actions.push(PropAction::AddModels(crate::document::ModelsFor::Job)),
        ),
        Selection::Model(name) => parts::model(ui, doc, m, (&name, picks), &mut actions),
        Selection::Layouts => {
            let mut add = false;
            group(
                ui,
                "Layouts",
                "A layout is one or more stocks with models arranged on them. \
                 A setup puts a layout on the machine and cuts it. New layout adds one.",
                doc.job
                    .layouts
                    .is_empty()
                    .then_some((Icon::Plus, "No layouts yet", "New layout")),
                || add = true,
            );
            if !doc.job.layouts.is_empty() {
                ui.add_space(theme::SPACE_3);
                add |= widgets::button(
                    ui,
                    Variant::Secondary,
                    Size::Sm,
                    Some(Icon::Plus),
                    "New layout",
                )
                .on_hover_text("a layout with one stock, to place models in")
                .clicked();
            }
            if add {
                doc.add_layout();
            }
        }
        Selection::Layout(name) => layout(ui, doc, m, &name),
        Selection::Stock(layout, name) => lit = stock::stock(ui, doc, m, (&layout, &name)),
        Selection::Part(layout, index) => {
            parts::part(ui, doc, m, (&layout, index), picks, &mut actions);
        }
        Selection::Setups => {
            let mut add = false;
            group(
                ui,
                "Setups",
                "A setup is one way the stock is clamped on the machine: which layout it \
                 cuts, which way up, and the operations that cut it. Select a setup to see \
                 it. Generate, at the foot of the window, works out its toolpaths. \
                 The + on this row in the tree adds a setup.",
                doc.job
                    .setups
                    .is_empty()
                    .then_some((Icon::Plus, "No setups yet", "New setup")),
                || add = true,
            );
            if add {
                doc.add_setup();
            }
        }
        Selection::Setup(name) => {
            fixture = setup::show(
                ui,
                doc,
                m,
                (&name, None),
                (picks, open.checks),
                &mut actions,
            );
        }
        Selection::Fixture(name, chosen) => {
            fixture = setup::show(
                ui,
                doc,
                m,
                (&name, Some(&chosen)),
                (picks, open.checks),
                &mut actions,
            );
        }
        Selection::Operation(setup, index) => {
            operation_tab = operation::show(
                ui,
                doc,
                m,
                (&setup, index),
                (picks, libraries),
                &mut actions,
            );
        }
        Selection::Outputs => {
            group(
                ui,
                "NC programs",
                "An NC program is the G-code the job writes for one machine: which machine, \
                 the folder it goes in, and which setups it writes. \
                 The + on this row in the tree adds a machine.",
                None,
                || {},
            );
            if doc.job.outputs.is_empty() {
                let detail = "Choose the machine this job is cut on, or create one. \
                              You need one before you can post.";
                widgets::empty_state(ui, Icon::NcProgram, "No machine yet", detail, |ui| {
                    let r =
                        widgets::button(ui, Variant::Secondary, Size::Sm, None, CHOOSE_A_MACHINE);
                    egui::Popup::menu(&r).show(|ui| {
                        if let Some(choice) = machine_items(ui, &doc.job, libraries) {
                            actions.push(PropAction::UseMachine(None, choice));
                        }
                    });
                });
            } else {
                ui.add_space(theme::SPACE_3);
                if widgets::button(ui, Variant::Secondary, Size::Sm, None, "Post all")
                    .on_hover_text("writes the G-code of every NC program into its folder")
                    .clicked()
                {
                    actions.push(PropAction::PostAll);
                }
            }
        }
        Selection::Output(name) => output::show(ui, doc, &name, libraries, &mut actions),
        Selection::OutputSetup(output, setup) => output::show_setup(ui, doc, &output, &setup),
    }
    // Variables made from a field's menu, put in with the formula that
    // reads them: one step to undo.
    for (name, variable) in camcraft_ui::field::formula::take_made(ui.ctx()) {
        doc.job.variables.insert(name, variable);
    }
    Panel {
        actions,
        operation_tab,
        lit,
        fixture,
    }
}

/// A group in the tree: what it holds, where `about` says anything, and,
/// when it holds nothing, the way to start it.
fn group(
    ui: &mut egui::Ui,
    title: &str,
    about: &str,
    empty: Option<(Icon, &str, &str)>,
    mut add: impl FnMut(),
) {
    ui.label(widgets::section_label(title));
    ui.add_space(theme::SPACE_2);
    if !about.is_empty() {
        hint(ui, about);
    }
    if let Some((icon, what, button)) = empty {
        widgets::empty_state(ui, icon, what, "", |ui| {
            if widgets::button(ui, Variant::Secondary, Size::Sm, Some(Icon::Plus), button).clicked()
            {
                add();
            }
        });
    }
}

/// Layout `name`'s panel: its name, what it holds, ways to add a stock or
/// make a model of the job a part of it, to copy it, and to remove it, or
/// why it cannot be; and its tabs.
fn layout(ui: &mut egui::Ui, doc: &mut Document, m: Measure, name: &str) {
    let Some(l) = doc.job.layout(name) else {
        doc.select(Selection::Layouts);
        return;
    };
    let (stocks, parts) = (l.stocks.len(), l.parts.len());
    let on_sheet = l.parts.iter().any(|p| p.sheet.is_some());
    let what = Selection::Layout(name.to_string());
    if header(
        ui,
        "Layout",
        ui.id().with(("layout", name)),
        name,
        (doc, what),
    ) {
        return;
    }
    let count = |n: usize, one: &str, many: &str| match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    };
    // What it has, then what a person can do with it.
    let has = format!(
        "{} and {}.",
        count(stocks, "stock", "stocks"),
        count(parts, "model", "models")
    );
    let next = if parts == 0 {
        "Add a model below, then select it in the tree to move it on the stock."
    } else if on_sheet {
        "A sheet arranges its models. Select one in the tree to set its copies \
         and turns, or a stock to set its size."
    } else {
        "Select a model in the tree to move, turn or scale it here, or a stock \
         to set its size."
    };
    hint(ui, &format!("{has} {next}"));
    ui.add_space(theme::SPACE_3);
    // The job's models it does not hold, any of which it may take as a part.
    let others: Vec<String> = doc
        .job
        .models
        .iter()
        .filter(|m| doc.job.layout(name).is_some_and(|l| !l.holds(&m.name)))
        .map(|m| m.name.clone())
        .collect();
    let mut part = None;
    form(ui, "layout-part", |ui| {
        widgets::row(ui, &camcraft_ui::help::topics::model::ADD_PART, |ui| {
            let shown = if others.is_empty() {
                "every model is in it"
            } else {
                "choose a model"
            };
            ui.add_enabled_ui(!others.is_empty(), |ui| {
                choice::Select::new(("add-part", name), shown).show(ui, |list| {
                    for m in &others {
                        if list.option(false, m.as_str()) {
                            part = Some(m.clone());
                        }
                    }
                });
            });
        });
    });
    if let Some(m) = part {
        doc.add_part(name, &m);
    }
    ui.add_space(theme::SPACE_3);
    let kept = doc.layout_kept(name);
    let mut asked = None;
    ui.horizontal_wrapped(|ui| {
        if widgets::button(
            ui,
            Variant::Secondary,
            Size::Sm,
            Some(Icon::Plus),
            "New stock",
        )
        .clicked()
        {
            asked = Some(LayoutAsk::Stock);
        }
        if widgets::button(
            ui,
            Variant::Secondary,
            Size::Sm,
            Some(Icon::Copy),
            "Duplicate",
        )
        .on_hover_text("a copy of it: the same stocks, with the models where they are")
        .clicked()
        {
            asked = Some(LayoutAsk::Duplicate);
        }
        let remove = ui
            .add_enabled_ui(kept.is_none(), |ui| {
                widgets::button(
                    ui,
                    Variant::Secondary,
                    Size::Sm,
                    Some(Icon::Trash),
                    "Delete",
                )
            })
            .inner
            .on_hover_text("deletes it and its stocks: its models stay in the job");
        if remove.clicked() {
            asked = Some(LayoutAsk::Remove);
        }
    });
    if let Some(why) = &kept {
        ui.add_space(theme::SPACE_2);
        hint(ui, &format!("It cannot be deleted: {why}."));
    }
    match asked {
        Some(LayoutAsk::Stock) => {
            doc.add_stock(name);
        }
        Some(LayoutAsk::Duplicate) => {
            doc.duplicate_layout(name);
        }
        Some(LayoutAsk::Remove) => {
            if let Err(why) = doc.remove_layout(name) {
                doc.note(
                    Level::Warn,
                    format!("Layout '{name}' was not deleted: {why}."),
                );
            }
            return;
        }
        None => {}
    }
    ui.add_space(theme::SPACE_3);
    tabs::rows(ui, doc, m, name);
    ui.add_space(theme::SPACE_3);
    let users: Vec<&str> = doc
        .job
        .setups
        .iter()
        .filter(|s| s.holds(name))
        .map(|s| s.name.as_str())
        .collect();
    if users.is_empty() {
        hint(ui, "No setup cuts it yet.");
    } else {
        hint(ui, &format!("Cut by {}.", users.join(", ")));
    }
}

/// What a layout's panel asks for, done once it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LayoutAsk {
    Stock,
    Duplicate,
    Remove,
}

/// Rename `what` of `doc` to `to`, or say why it cannot be.
fn rename(doc: &mut Document, what: &Selection, to: &str) -> Result<(), String> {
    match what {
        Selection::Variable(name) => doc.rename_variable(name, to),
        Selection::Model(name) => doc.rename_model(name, to),
        // A part is named by its model.
        Selection::Part(layout, index) => {
            let Some(name) = doc
                .job
                .layout(layout)
                .and_then(|l| l.parts.get(*index))
                .map(|p| p.model.clone())
            else {
                return Err("there is no such model".into());
            };
            doc.rename_model(&name, to)
        }
        Selection::Layout(name) => doc.rename_layout(name, to),
        Selection::Stock(layout, name) => doc.rename_stock(layout, name, to),
        Selection::Setup(name) => doc.rename_setup(name, to),
        Selection::Operation(setup, index) => doc.rename_operation(setup, *index, to),
        Selection::Output(name) => doc.rename_output(name, to),
        _ => Err("it has no name to change".into()),
    }
}

/// The top of an entity's panel: what it is, and its name, `current`, in a
/// field that renames `what`. Whether it was renamed, the rest of the panel
/// then to be drawn under its new name.
fn header(
    ui: &mut egui::Ui,
    kind: &str,
    id: egui::Id,
    current: &str,
    (doc, what): (&mut Document, Selection),
) -> bool {
    ui.label(widgets::section_label(kind));
    ui.add_space(theme::SPACE_2);
    let mut renamed = false;
    form(ui, id.with("header"), |ui| {
        renamed = widgets::row(ui, &app::NAME, |ui| {
            name_field(ui, id.with("name"), current, (doc, &what), 200.0)
        });
    });
    renamed
}

/// A name, `current`, in a field `width` wide that renames `what` once what
/// is typed is taken ([`field::checked`]): a name another has, or none, is
/// refused there and says why. Whether it was renamed.
fn name_field(
    ui: &mut egui::Ui,
    id: egui::Id,
    current: &str,
    (doc, what): (&mut Document, &Selection),
    width: f32,
) -> bool {
    typed::named("name", || {
        ui.add(
            field::checked(current, |to| rename(doc, what, to))
                .id(id)
                .width(width),
        )
    })
    .changed()
}

/// Why setup `name` cannot be generated, if it cannot: the tree's dot says it
/// cannot, and this says why.
fn cannot_generate(ui: &mut egui::Ui, doc: &Document, name: &str) {
    if let Some(why) = doc.cannot_generate(name, None) {
        widgets::diagnostic(ui, widgets::Level::Warn, &why, |_| {});
        ui.add_space(theme::SPACE_3);
    }
}

/// A button that opens a window, `about` it on hover, lit while it is open
/// and closing it when pressed again: whether it was pressed.
pub(crate) fn window_button(ui: &mut egui::Ui, open: bool, text: &str, about: &str) -> bool {
    window_button_on(ui, open, text, about, None)
}

/// As [`window_button`], edged with a hairline on `frame` where it is given:
/// for one that stands alone in a panel, where bare words do not read as a
/// button.
fn window_button_on(
    ui: &mut egui::Ui,
    open: bool,
    text: &str,
    about: &str,
    frame: Option<egui::Color32>,
) -> bool {
    let r = widgets::lit_button(ui, open, text, theme::TEXT_BASE, frame).on_hover_text(if open {
        format!("{about}: click to close it")
    } else {
        about.to_string()
    });
    camcraft_ui::typed::note_input(camcraft_ui::typed::Input::Window, r.id);
    r.clicked()
}

/// The job's unit, the first thing on its panel: what its fields, readouts
/// and formulas show and read. Changed, every formula keeps what it comes
/// to ([`Document::change_unit`]); where one would not, the unit stays, and
/// why is said under the choice until it is chosen again.
fn unit_row(ui: &mut egui::Ui, doc: &mut Document) {
    let refused_id = egui::Id::new(("unit refused", doc.id));
    let mut unit = doc.job.unit;
    form(ui, "job-unit", |ui| {
        widgets::row(ui, &camcraft_ui::help::topics::variables::JOB_UNIT, |ui| {
            let units = [
                (LengthUnit::Mm, "millimetres"),
                (LengthUnit::Inch, "inches"),
            ];
            typed::named("unit", || choice::segmented(ui, &mut unit, &units));
        });
    });
    if unit != doc.job.unit {
        let refused = doc.change_unit(unit).err();
        ui.data_mut(|d| match refused {
            Some(why) => {
                d.insert_temp(refused_id, why);
            }
            None => {
                d.remove_temp::<Vec<UnitRefused>>(refused_id);
            }
        });
    }
    // Said while the job still has a formula it names as it was: fixed or
    // removed, it goes.
    let refused: Vec<UnitRefused> = ui
        .data(|d| d.get_temp::<Vec<UnitRefused>>(refused_id))
        .unwrap_or_default()
        .into_iter()
        .filter(|r| doc.still_has(r))
        .collect();
    if refused.is_empty() {
        ui.data_mut(|d| d.remove_temp::<Vec<UnitRefused>>(refused_id));
    } else {
        let why = refused
            .iter()
            .map(|r| r.line.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        ui.add_space(theme::SPACE_2);
        widgets::diagnostic(
            ui,
            widgets::Level::Err,
            &format!(
                "The unit was not changed, because these formulas would no longer give the same values.\n{why}"
            ),
            |_| {},
        );
    }
    ui.add_space(theme::SPACE_4);
}

/// The job's panel: its unit, file, tolerance and tools, and a way to its
/// log, lit while the log is open.
fn job(
    ui: &mut egui::Ui,
    doc: &mut Document,
    m: Measure,
    log_open: bool,
    actions: &mut Vec<PropAction>,
) {
    ui.label(widgets::section_label("Job"));
    ui.add_space(theme::SPACE_2);
    // A job of metal starts at a metal's tolerance, and goes back to it.
    let new = camcraft_job::Job {
        tolerance: doc.job.starting_tolerance(),
        ..camcraft_job::Job::default()
    };
    let metal = doc.job.has_metal_stock();
    unit_row(ui, doc);
    let mut d = Form::of(&doc.job, &new)
        .keeps_none("the job's own settings keep no formula: formulas read them");
    form(ui, "job", |ui| {
        widgets::key_label(ui, "File");
        match &doc.path {
            // One line, cut where it is longer than the panel: the whole of it
            // under the pointer.
            Some(p) => ui
                .add(
                    egui::Label::new(widgets::mono(p.display().to_string(), theme::TEXT_SM))
                        .truncate(),
                )
                .on_hover_text(p.display().to_string()),
            None => hint(ui, "not saved yet"),
        };
        ui.end_row();
        d.row(ui, &app::TOLERANCE, "tolerance", |ui| {
            // A tolerance is in thousandths: a length's step would be a
            // hundred of it.
            ui.add(
                m.field(
                    &mut doc.job.tolerance,
                    camcraft_job::quantity::Quantity::Length,
                )
                .within(limits::TOLERANCE)
                .step(0.001),
            );
            if metal {
                hint(ui, "a metal's default");
            }
        });
    });
    d.apply(&mut doc.job);

    // The job's log, under its settings where it is seen, not at the end of
    // the panel's heading.
    ui.add_space(theme::SPACE_3);
    let ground = theme::egui_color(theme::surface_1());
    if window_button_on(
        ui,
        log_open,
        "Log",
        "what happened in this job",
        Some(ground),
    ) {
        actions.push(PropAction::ToggleLog);
    }

    ui.add_space(theme::SPACE_4);
    let used = doc.used_tools();
    // Each under its number on the machine the setup in hand is for.
    let machine = doc
        .active
        .as_deref()
        .or_else(|| doc.job.setups.first().map(|s| s.name.as_str()))
        .and_then(|s| doc.shown_machine_of(s));
    let numbers = machine
        .as_deref()
        .map(|m| doc.job.tool_numbers_on(Some(m)))
        .unwrap_or_default();
    widgets::card(
        ui,
        Some("Tools in this job"),
        |_| {},
        |ui| {
            if doc.job.tools.is_empty() {
                hint(
                    ui,
                    "No tools in this job yet. An operation's Select tool adds one.",
                );
            }
            egui::Grid::new("job-tools")
                .num_columns(4)
                .spacing([theme::SPACE_3, theme::ROW_GAP])
                .show(ui, |ui| {
                    for (name, t) in &doc.job.tools {
                        match numbers.get(name.as_str()) {
                            Some(n) => widgets::tag(ui, &format!("T{}", n.number))
                                .on_hover_text(number_said(machine.as_deref())),
                            None => ui.label(""),
                        };
                        ui.label(name);
                        ui.label(
                            widgets::mono(
                                format!("{} Ø{}", kind_name(t.kind), m.length_trimmed(t.diameter)),
                                theme::TEXT_SM,
                            )
                            .color(theme::egui_color(theme::text_3())),
                        );
                        if used.contains(name) {
                            ui.label("");
                        } else {
                            hint(ui, "unused, so it is dropped when you save");
                        }
                        ui.end_row();
                    }
                });
        },
    );
}

/// Warn of a rename that could not be made.
fn renamed(doc: &mut Document, result: Result<(), String>) -> bool {
    match result {
        Ok(()) => true,
        Err(e) => {
            doc.note(Level::Warn, e);
            false
        }
    }
}

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::float_cmp
)]
mod tests_formulas;

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests_ranges;

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests_inputs;

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests_tab;

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests_places;

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    /// No tools nor machines of the person's nor System ones to follow or
    /// choose from: these tests are not about them.
    fn no_machines() -> Libraries<'static> {
        static NONE: std::collections::BTreeMap<String, camcraft_job::Machine> =
            std::collections::BTreeMap::new();
        Libraries {
            tools: None,
            machines: Some(&NONE),
            system_machines: &[],
        }
    }

    /// Every input of every operation tab, for every strategy, is bound to a
    /// setting there is. Drawn at an operation's defaults, none shows as
    /// changed; drawn with its optional groups given, every setting the tabs
    /// ask about names one of an operation's, so none is mistyped.
    #[test]
    fn every_operation_input_is_bound_to_a_setting() {
        use camcraft_job::{Finishing, Leads, ToolSpec};
        use camcraft_ui::form::ASKED;
        let (mut doc, setup) = crate::document::with_plate();
        doc.job.tools.insert(
            "t".into(),
            ToolSpec {
                diameter: 6.0,
                ..ToolSpec::default()
            },
        );
        let strategies: Vec<_> = crate::browser::operation_groups()
            .into_iter()
            .flat_map(|(_, sections)| sections.into_iter().flatten())
            .map(|(_, s)| s)
            .collect();
        let mut fonts = false;
        let mut h = Harness::new_ui_state(
            move |ui, doc: &mut Document| {
                if !fonts {
                    theme::apply(ui.ctx());
                    fonts = true;
                    return;
                }
                show(
                    ui,
                    doc,
                    Measure::Metric,
                    ViewPicks::default(),
                    &no_machines(),
                    crate::properties::Open::default(),
                );
            },
            doc,
        );
        h.run();
        let resets = |h: &Harness<'_, Document>| {
            h.query_all_by(|n| n.label().is_some_and(|l| l.contains('\u{e148}')))
                .count()
        };
        let tab = |h: &mut Harness<'_, Document>, k: usize| {
            h.ctx
                .data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), k));
            h.run();
        };
        for strategy in strategies {
            let name = strategy.name();
            let doc = h.state_mut();
            doc.job.setups[0].operations.clear();
            let i = doc.add_operation(&setup, strategy).unwrap();
            doc.use_tool(&setup, i, "t".into(), None);
            doc.select(Selection::Operation(setup.clone(), i));
            for k in 0..5 {
                tab(&mut h, k);
                assert_eq!(resets(&h), 0, "{name}, tab {k}: changed at its defaults");
            }
            // Its optional groups given, so their settings are drawn too.
            let op = h.state_mut().operation_mut(&setup, i).unwrap();
            op.passes.finishing = Some(Finishing::default());
            op.linking.leads = Some(Leads::default());
            ASKED.with(|a| a.borrow_mut().clear());
            for k in 0..5 {
                tab(&mut h, k);
            }
            let wrong: Vec<String> = ASKED.with(|a| {
                a.borrow()
                    .iter()
                    .filter(|(.., names)| !names)
                    .map(|(of, path, _)| format!("{of}: {path}"))
                    .collect()
            });
            assert!(wrong.is_empty(), "{name}: no such setting: {wrong:?}");
        }
    }

    /// In a job in inches, a new operation of every strategy starts at round
    /// inch values, and its tabs show none of them as changed.
    #[test]
    #[allow(clippy::float_cmp)]
    fn a_new_operation_in_inches_shows_nothing_changed() {
        use camcraft_job::{LengthUnit, ToolSpec, starting};
        let (mut doc, setup) = crate::document::with_plate();
        doc.job.unit = LengthUnit::Inch;
        doc.job.tools.insert(
            "t".into(),
            ToolSpec {
                diameter: 6.35,
                ..ToolSpec::default()
            },
        );
        let strategies: Vec<_> = crate::browser::operation_groups()
            .into_iter()
            .flat_map(|(_, sections)| sections.into_iter().flatten())
            .map(|(_, s)| s)
            .collect();
        let mut fonts = false;
        let mut h = Harness::new_ui_state(
            move |ui, doc: &mut Document| {
                if !fonts {
                    theme::apply(ui.ctx());
                    fonts = true;
                    return;
                }
                show(
                    ui,
                    doc,
                    Measure::Imperial,
                    ViewPicks::default(),
                    &no_machines(),
                    crate::properties::Open::default(),
                );
            },
            doc,
        );
        h.run();
        for strategy in strategies {
            let name = strategy.name();
            let doc = h.state_mut();
            doc.job.setups[0].operations.clear();
            let i = doc.add_operation(&setup, strategy).unwrap();
            doc.use_tool(&setup, i, "t".into(), None);
            doc.select(Selection::Operation(setup.clone(), i));
            let op = doc.operation(&setup, i).unwrap();
            let retract = starting::RETRACT_HEIGHT.of(LengthUnit::Inch);
            assert_eq!(op.heights.retract.offset, retract, "{name}");
            assert_eq!(op.linking.safe_distance, 2.032, "{name}");
            for k in 0..5 {
                h.ctx
                    .data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), k));
                h.run();
                let resets = h
                    .query_all_by(|n| n.label().is_some_and(|l| l.contains('\u{e148}')))
                    .count();
                assert_eq!(resets, 0, "{name}, tab {k}: changed at its defaults");
            }
        }
    }

    /// Every row of every operation tab, for every strategy, is its setting's
    /// entry's ([`camcraft_job::entries`]): shown by a label and help
    /// the entry has, on the tab it says, saying what a value left out is as
    /// it says, with the help saying the rule a value left out is worked out
    /// by. Each of a strategy's settings the entries show is drawn.
    #[test]
    fn every_operation_row_is_its_settings_entry() {
        use camcraft_job::entries;
        let mut wrong: Vec<String> = Vec::new();
        let mut drawn: std::collections::BTreeSet<(String, &'static str)> =
            std::collections::BTreeSet::new();
        for (name, op, k, rows) in operation_rows() {
            for row in rows {
                for path in row.path.split(',') {
                    let Some(entry) = entries::of(path, &name) else {
                        wrong.push(format!(
                            "{name}: `{path}` (\"{}\") has no entry: declare it in \
                             camcraft-job's entries/",
                            row.label
                        ));
                        continue;
                    };
                    drawn.insert((name.clone(), entry.path));
                    let shown = entry.shown().find(|s| {
                        s.label == row.label
                            && camcraft_ui::help::topics::named(s.help).is_some_and(|t| {
                                (t.title.to_string(), t.text.to_string()) == row.topic
                            })
                    });
                    if shown.is_none() {
                        wrong.push(format!(
                            "{name}: `{path}` is shown as \"{}\" with the help '{}', which its \
                             entry does not say (it says {:?}): bring the panel, its help topic \
                             or the entry up to date",
                            row.label,
                            row.topic.0,
                            entry.shown().map(|s| (s.label, s.help)).collect::<Vec<_>>()
                        ));
                    }
                    if let Some(absent) = &row.absent {
                        let says = entry.left_out_words(&op);
                        if !says
                            .as_ref()
                            .is_some_and(|w| absent.starts_with(w.as_str()))
                        {
                            wrong.push(format!(
                                "{name}: `{path}` left out says \"{absent}\", and its entry \
                                 {says:?}: take the panel's words from the entry"
                            ));
                        }
                    }
                    let tab = entry.tab.map(|t| t as usize);
                    if tab != Some(k) {
                        wrong.push(format!(
                            "{name}: `{path}` is drawn on tab {k}, and its entry says {:?}",
                            entry.tab
                        ));
                    }
                }
            }
        }
        // Each of a strategy's own settings with a row is drawn: those every
        // operation has are drawn only where its strategy reads them.
        for name in crate::browser::operation_groups()
            .into_iter()
            .flat_map(|(_, sections)| sections.into_iter().flatten())
            .map(|(_, s)| s.name().to_string())
        {
            for e in entries::all().filter(|e| {
                e.of.has(&name) && e.shown().next().is_some() && !e.of_every_operation()
            }) {
                if !drawn.contains(&(name.clone(), e.path)) {
                    wrong.push(format!(
                        "{name}: `{}`'s entry shows it as {:?}, and no tab draws it",
                        e.path,
                        e.shown().map(|s| s.label).collect::<Vec<_>>()
                    ));
                }
            }
        }
        // Each label an entry has is its help topic's title; the first's help
        // says what a value left out is worked out to, where a rule says.
        for e in entries::all() {
            if let (Some(rule), Some(first)) = (e.rule_words(), e.shown().next())
                && !camcraft_ui::help::topics::named(first.help)
                    .is_some_and(|t| t.text.contains(rule))
            {
                wrong.push(format!(
                    "`{}`'s help {} does not say what a value left out is, \"{rule}\": say it \
                     in its topic in help/topics/",
                    e.path, first.help
                ));
            }
            for s in e.shown() {
                match camcraft_ui::help::topics::named(s.help) {
                    Some(t) if t.title == s.label => {}
                    Some(t) => wrong.push(format!(
                        "`{}` is shown as \"{}\" and its help {} is titled '{}': a topic's title \
                         is its row's label",
                        e.path, s.label, s.help, t.title
                    )),
                    None => wrong.push(format!(
                        "`{}`'s entry names the help {}, which there is not",
                        e.path, s.help
                    )),
                }
            }
        }
        wrong.sort();
        wrong.dedup();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// Every operation tab's rows, as each strategy's new operation draws
    /// them, and again with every optional group and switch that shows more
    /// turned on: by strategy, the operation drawn, and the tab.
    fn operation_rows() -> Vec<(
        String,
        camcraft_job::Operation,
        usize,
        Vec<camcraft_ui::form::Row>,
    )> {
        use camcraft_job::{Finishing, Leads, StrategySpec, ToolSpec};
        use camcraft_ui::form::ROWS;
        let (mut doc, setup) = crate::document::with_plate();
        doc.job.tools.insert(
            "t".into(),
            ToolSpec {
                diameter: 6.0,
                ..ToolSpec::default()
            },
        );
        let strategies: Vec<_> = crate::browser::operation_groups()
            .into_iter()
            .flat_map(|(_, sections)| sections.into_iter().flatten())
            .map(|(_, s)| s)
            .collect();
        let mut fonts = false;
        let mut h = Harness::new_ui_state(
            move |ui, doc: &mut Document| {
                if !fonts {
                    theme::apply(ui.ctx());
                    fonts = true;
                    return;
                }
                show(
                    ui,
                    doc,
                    Measure::Metric,
                    ViewPicks::default(),
                    &no_machines(),
                    crate::properties::Open::default(),
                );
            },
            doc,
        );
        h.run();
        let mut out = Vec::new();
        for strategy in strategies {
            let name = strategy.name().to_string();
            for more in [false, true] {
                let doc = h.state_mut();
                doc.job.setups[0].operations.clear();
                let i = doc.add_operation(&setup, strategy).unwrap();
                doc.use_tool(&setup, i, "t".into(), None);
                doc.select(Selection::Operation(setup.clone(), i));
                let op = h.state_mut().operation_mut(&setup, i).unwrap();
                if more {
                    op.passes.finishing = Some(Finishing::default());
                    op.linking.leads = Some(Leads::default());
                    op.passes.stepdown = Some(2.0);
                    op.passes.feed_optimization = Some(Default::default());
                    op.passes.smoothing = true;
                    match &mut op.strategy {
                        StrategySpec::Adaptive {
                            rest_machining,
                            shallow_areas,
                            slot_clearing,
                            ..
                        } => {
                            *rest_machining = true;
                            *shallow_areas = true;
                            *slot_clearing = true;
                        }
                        StrategySpec::Adaptive2d { slot_clearing, .. } => *slot_clearing = true,
                        StrategySpec::Trace {
                            keep_tool_down,
                            lead_in,
                            ..
                        } => {
                            *keep_tool_down = true;
                            *lead_in = true;
                        }
                        StrategySpec::Drill { peck_by_depth, .. } => *peck_by_depth = true,
                        StrategySpec::Bore {
                            use_ramp_angle,
                            multiple_passes,
                            ..
                        } => {
                            *use_ramp_angle = false;
                            *multiple_passes = true;
                        }
                        StrategySpec::Circular {
                            multiple_passes, ..
                        }
                        | StrategySpec::Thread {
                            multiple_passes, ..
                        } => *multiple_passes = true,
                        _ => {}
                    }
                }
                let op = op.clone();
                for k in 0..5_usize {
                    ROWS.with(|r| r.borrow_mut().clear());
                    h.ctx
                        .data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), k));
                    h.run();
                    let rows = ROWS.with(|r| r.borrow().clone());
                    out.push((name.clone(), op.clone(), k, rows));
                }
            }
        }
        out
    }

    /// The settings the asked forms named, that name none.
    fn no_such_settings() -> Vec<String> {
        camcraft_ui::form::ASKED.with(|a| {
            a.borrow()
                .iter()
                .filter(|(.., names)| !names)
                .map(|(of, path, _)| format!("{of}: {path}"))
                .collect()
        })
    }

    /// The other panels' inputs, as the operation's: a new job's setup on each
    /// of its tabs, its stock of either shape, its model, the job itself, and
    /// every page of a new tool and its preset, show nothing changed; and every
    /// setting they ask about names one.
    #[test]
    fn every_other_input_is_bound_to_a_setting() {
        use camcraft_job::{FixedBox, Preset, StockSpec, ToolKind, ToolSpec};
        use camcraft_ui::form::ASKED;
        let (doc, setup) = crate::document::with_plate();
        let mut fonts = false;
        let mut h = Harness::new_ui_state(
            move |ui, doc: &mut Document| {
                if !fonts {
                    theme::apply(ui.ctx());
                    fonts = true;
                    return;
                }
                show(
                    ui,
                    doc,
                    Measure::Metric,
                    ViewPicks::default(),
                    &no_machines(),
                    crate::properties::Open::default(),
                );
            },
            doc,
        );
        h.run();
        let resets = |h: &Harness<'_, Document>| {
            h.query_all_by(|n| n.label().is_some_and(|l| l.contains('\u{e148}')))
                .count()
        };
        ASKED.with(|a| a.borrow_mut().clear());
        let stock = h.state().job.layouts[0].stocks[0].name.clone();
        for (what, selection, tab) in [
            (
                "setup's parts",
                Selection::Setup(setup.clone()),
                Some(0_usize),
            ),
            ("setup's fixtures", Selection::Setup(setup.clone()), Some(1)),
            ("setup's position", Selection::Setup(setup.clone()), Some(2)),
            (
                "NC program",
                Selection::Output(crate::test_jobs::MACHINE.into()),
                None,
            ),
            ("NC programs", Selection::Outputs, None),
            ("layout", Selection::Layout("Layout 1".into()), None),
            (
                "stock",
                Selection::Stock("Layout 1".into(), stock.clone()),
                None,
            ),
            ("model", Selection::Model("p".into()), None),
            ("part", Selection::Part("Layout 1".into(), 0), None),
            ("job", Selection::Job, None),
        ] {
            h.state_mut().select(selection);
            if let Some(k) = tab {
                h.ctx
                    .data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), k));
            }
            h.run();
            assert_eq!(resets(&h), 0, "{what}: changed as new");
        }
        // An NC program writing two setups, one of them some of its
        // operations ticked one by one, at another work offset under a name
        // of its own: every row a setting, and those changed shown so.
        {
            let doc = h.state_mut();
            let second = doc.add_setup();
            let o = doc.output_mut(crate::test_jobs::MACHINE).unwrap();
            assert!(o.includes(&second), "a new setup, where every setup is");
            o.setups[0].operations = Some(Vec::new());
            o.setups[1].wcs = 55;
            o.setups[1].file = Some("second_side".into());
            doc.select(Selection::Output(crate::test_jobs::MACHINE.into()));
        }
        ASKED.with(|a| a.borrow_mut().clear());
        h.run();
        h.run();
        assert_eq!(resets(&h), 0, "each setup's are on its own panel");
        let first = h.state().job.setups[0].name.clone();
        let second = h.state().job.setups[1].name.clone();
        // Fewer operations than it could write: no setting of a new one's.
        for (which, changed) in [(first, 0), (second, 2)] {
            let program = crate::test_jobs::MACHINE.to_string();
            h.state_mut().select(Selection::OutputSetup(program, which));
            h.run();
            h.run();
            assert_eq!(resets(&h), changed, "its work offset and file name");
        }
        let asked: Vec<String> =
            ASKED.with(|a| a.borrow().iter().map(|(_, p, _)| p.clone()).collect());
        for path in [
            "machine",
            "folder",
            "files",
            "auto",
            "setup.1.wcs",
            "setup.1.file",
            "setup.0.operations",
        ] {
            assert!(
                asked.iter().any(|p| p == path),
                "{path} not drawn: {asked:?}"
            );
        }
        let wrong = no_such_settings();
        assert!(wrong.is_empty(), "no such setting: {wrong:?}");
        // A box of its own size: what a fixed box starts as, for the models.
        h.state_mut()
            .select(Selection::Stock("Layout 1".into(), stock.clone()));
        h.state_mut().job.layouts[0].stocks[0].spec =
            StockSpec::FixedBox(FixedBox::centred([1.0; 3]));
        h.run();
        h.run();
        let wrong = no_such_settings();
        assert!(wrong.is_empty(), "no such setting: {wrong:?}");

        // A sheet, turning its parts by a step, so the step's row is drawn
        // too: nothing changed as a new one starts, every row a setting. No
        // worker arranges it here, so its drawing spins as it waits: a few
        // frames are drawn, not as many as it takes to stop.
        use camcraft_job::{Arranged, Rotation};
        let mut sheet = Arranged::new([2440.0, 1220.0, 18.0]);
        h.state_mut().job.layouts[0].stocks[0].spec = StockSpec::Arranged(sheet.clone());
        crate::document::put_on_sheet(&mut h.state_mut().job.layouts[0].parts[0], &stock);
        h.run_steps(4);
        // Its kind is not one: a job file must give it, so it has no
        // default to go back to.
        assert_eq!(resets(&h), 0, "a sheet: changed as new");
        sheet.rotation = Rotation::Step(15.0);
        h.state_mut().job.layouts[0].stocks[0].spec = StockSpec::Arranged(sheet.clone());
        ASKED.with(|a| a.borrow_mut().clear());
        h.run_steps(4);
        let wrong = no_such_settings();
        assert!(wrong.is_empty(), "no such setting: {wrong:?}");
        // Its part of several copies, with turns of its own by a step, so
        // that step's row is drawn too: its copies, its turns and its step
        // each changed, every row a setting, on the sheet's panel and on the
        // part's.
        {
            let part = &mut h.state_mut().job.layouts[0].parts[0];
            part.copies = 4;
            part.turns = Some(Rotation::Step(30.0));
        }
        for selection in [
            Selection::Stock("Layout 1".into(), stock.clone()),
            Selection::Part("Layout 1".into(), 0),
        ] {
            h.state_mut().select(selection);
            ASKED.with(|a| a.borrow_mut().clear());
            h.run_steps(4);
            let wrong = no_such_settings();
            assert!(wrong.is_empty(), "no such setting: {wrong:?}");
            let asked: Vec<String> =
                ASKED.with(|a| a.borrow().iter().map(|(_, p, _)| p.clone()).collect());
            for path in ["copies", "turns", "turns.step"] {
                assert!(
                    asked.iter().any(|p| p == path),
                    "{path} not drawn: {asked:?}"
                );
            }
        }

        // A new tool of each kind, with a preset, on every page.
        for kind in [
            ToolKind::Flat,
            ToolKind::Ball,
            ToolKind::Bullnose,
            ToolKind::Cone,
            ToolKind::ThreadMill,
        ] {
            let tool = ToolSpec {
                kind,
                diameter: 6.0,
                pitch: (kind == ToolKind::ThreadMill).then_some(1.0),
                presets: vec![Preset {
                    name: "wood".into(),
                    ..Preset::default()
                }],
                ..ToolSpec::default()
            };
            for page in 0..5_usize {
                ASKED.with(|a| a.borrow_mut().clear());
                let mut fonts = false;
                let mut t = Harness::new_ui_state(
                    move |ui, tool: &mut ToolSpec| {
                        if !fonts {
                            theme::apply(ui.ctx());
                            fonts = true;
                            return;
                        }
                        let id = ui.id().with("tool-page");
                        ui.data_mut(|d| d.insert_temp(id, page));
                        crate::tools::editor::tool_fields(
                            ui,
                            tool,
                            Measure::Metric,
                            true,
                            &crate::tools::editor::WorkFor::default(),
                        );
                    },
                    tool.clone(),
                );
                t.run();
                t.run();
                let count = t
                    .query_all_by(|n| n.label().is_some_and(|l| l.contains('\u{e148}')))
                    .count();
                assert_eq!(count, 0, "{kind:?}, page {page}: changed as new");
                let wrong = no_such_settings();
                assert!(
                    wrong.is_empty(),
                    "{kind:?}, page {page}: no such setting: {wrong:?}"
                );
            }
        }
    }

    /// A boundary set to what is picked, with nothing picked, starts picking
    /// faces in the view at once; shown again as it is, it does not.
    #[test]
    fn a_boundary_set_to_picks_starts_picking() {
        use camcraft_job::StrategySpec;
        use std::cell::RefCell;
        use std::rc::Rc;
        let (mut doc, setup) = crate::document::with_plate();
        let parallel = crate::browser::operation_groups()
            .into_iter()
            .flat_map(|(_, sections)| sections.into_iter().flatten())
            .map(|(_, s)| s)
            .find(|s| matches!(s, StrategySpec::Parallel { .. }))
            .unwrap();
        let i = doc.add_operation(&setup, parallel).unwrap();
        doc.select(Selection::Operation(setup.clone(), i));
        let asked: Rc<RefCell<Vec<PropAction>>> = Rc::default();
        let (said, mut fonts) = (asked.clone(), false);
        let mut h = Harness::new_ui_state(
            move |ui, doc: &mut Document| {
                if !fonts {
                    theme::apply(ui.ctx());
                    fonts = true;
                    return;
                }
                let panel = show(
                    ui,
                    doc,
                    Measure::Metric,
                    ViewPicks::default(),
                    &no_machines(),
                    crate::properties::Open::default(),
                );
                said.borrow_mut().extend(panel.actions);
            },
            doc,
        );
        h.run();
        h.ctx
            .data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 1_usize));
        h.run();
        assert!(asked.borrow().is_empty(), "{:?}", asked.borrow());
        h.get_by(|n| {
            n.role() == egui::accesskit::Role::ComboBox
                && n.value().as_deref() == Some("the part's silhouette")
        })
        .click();
        h.run();
        h.get_by_label("picked faces and edges").click();
        h.run();
        assert_eq!(
            *asked.borrow(),
            [PropAction::Arm(Slot::Faces {
                setup: setup.clone(),
                op: i
            })]
        );
        // Drawn again with the boundary as it now is: nothing more is asked.
        asked.borrow_mut().clear();
        h.run();
        assert!(asked.borrow().is_empty(), "{:?}", asked.borrow());
    }

    /// Add group adds a group doing the other of what the model does, and
    /// starts picking its faces at once. A group taken out before the one
    /// being picked into leaves picking in that one, at its place now; the
    /// one being picked into taken out stops picking.
    #[test]
    fn a_group_is_picked_into_as_it_is_added_and_others_go() {
        use camcraft_job::{StrategySpec, SurfaceAction};
        use std::cell::RefCell;
        use std::rc::Rc;
        let (mut doc, setup) = crate::document::with_plate();
        let i = doc
            .add_operation(&setup, StrategySpec::Parallel { angle: 0.0 })
            .unwrap();
        doc.select(Selection::Operation(setup.clone(), i));
        let asked: Rc<RefCell<Vec<PropAction>>> = Rc::default();
        let (said, mut fonts) = (asked.clone(), false);
        // The job, and the slot being picked into as the app would have it;
        // tall enough for three groups' cards.
        let mut h = Harness::builder()
            .with_size(egui::vec2(600.0, 1600.0))
            .build_ui_state(
                move |ui, (doc, armed): &mut (Document, Option<Slot>)| {
                    if !fonts {
                        theme::apply(ui.ctx());
                        fonts = true;
                        return;
                    }
                    let picks = ViewPicks {
                        armed: armed.as_ref(),
                        shown: None,
                    };
                    let panel = show(
                        ui,
                        doc,
                        Measure::Metric,
                        picks,
                        &no_machines(),
                        crate::properties::Open::default(),
                    );
                    for a in panel.actions {
                        match &a {
                            PropAction::Arm(slot) => *armed = Some(slot.clone()),
                            PropAction::Disarm => *armed = None,
                            _ => continue,
                        }
                        said.borrow_mut().push(a);
                    }
                },
                (doc, None),
            );
        h.run();
        h.ctx
            .data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 1_usize));
        h.run();
        let into = |group, groups| Slot::GroupFaces {
            setup: setup.clone(),
            op: i,
            group,
            groups,
        };
        for k in 0..3 {
            h.get_by_label("Add group").click();
            h.run();
            assert_eq!(
                asked.borrow().last(),
                Some(&PropAction::Arm(into(k, k + 1)))
            );
        }
        let groups = |h: &Harness<'_, (Document, Option<Slot>)>| {
            h.state().0.job.setups[0].operations[i]
                .surfaces
                .groups
                .len()
        };
        let op = &h.state().0.job.setups[0].operations[i];
        assert!(
            op.surfaces
                .groups
                .iter()
                .all(|g| g.action == SurfaceAction::Avoid && g.faces.is_empty())
        );

        // Picking into the third, the first taken out.
        h.get_all_by_label("remove the group")
            .next()
            .unwrap()
            .click();
        h.run();
        assert_eq!(groups(&h), 2);
        assert_eq!(h.state().1, Some(into(1, 2)));
        // The one being picked into taken out.
        h.get_all_by_label("remove the group")
            .nth(1)
            .unwrap()
            .click();
        h.run();
        assert_eq!(groups(&h), 1);
        assert_eq!(h.state().1, None);
    }
}

/// What a tool's T number, shown beside it, is: its number on machine
/// `machine`, where there is one.
pub(super) fn number_said(machine: Option<&str>) -> String {
    machine.map_or_else(
        || "its tool number".into(),
        |m| format!("its tool number on {m}"),
    )
}
