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
mod operation;
mod output;
mod parts;
mod setup;
mod sheet;
mod stock;
mod variables;
mod work_zero;

pub use operation::{HeightPlanes, OperationTab, show_tab_of};
pub use output::output_dot;
/// Where a sheet's chosen part is kept: the snapshots choose one.
#[cfg(all(test, feature = "ui-snapshots"))]
pub(crate) use sheet::chosen_id;
pub use variables::rename_next as rename_variable_next;

use camcraft_core::job::LengthUnit;
use eframe::egui;

use crate::document::{Document, Level, Selection};
use crate::help::topics::app;
use crate::machines::Which;
use crate::picking::slots::{PickList, Shown, Slot};
use crate::tools::drawing::kind_name;
use crate::ui::defaults::Defaults;
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::widgets::{self, Icon, Size, Variant, form, hint};
use crate::worker::DocId;
use camcraft_session::library::follow::Libraries;

/// Something the panel asks the app to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropAction {
    /// Pick model files to add, and to add to the named setup too.
    AddModels(Option<String>),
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
    /// Use machine `which` of the machine library or the System ones for NC
    /// program `name`: `(name, which)`.
    UseMachine(String, Which),
    /// Open the machine library, where a machine is made.
    OpenMachines,
    /// Open the machine library on the job's machine `name`.
    ShowMachine(String),
    /// Open the tool library on the job's tool `name`.
    ShowTool(String),
    /// Give the job's tool `name` a number no other tool of the job has:
    /// in the tool library, where it follows a tool there.
    Renumber(String),
    /// Fill `slot` by picking in the view.
    Arm(Slot),
    /// Stop picking.
    Disarm,
    /// Row `i` of a list of picked faces or edges is under the pointer.
    HoverRow(PickList, usize),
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
/// `libraries`, from which an NC program's machine is chosen too.
pub fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    m: Measure,
    picks: ViewPicks<'_>,
    libraries: &Libraries<'_>,
) -> Panel {
    let mut actions = Vec::new();
    let mut operation_tab = None;
    let mut lit = None;
    let mut fixture = None;
    // Deleting a variable formulas read waits on an answer.
    variables::asking(ui.ctx(), doc);
    // A name being typed when something else was chosen: its field will not be
    // drawn to say it was left, so it is applied here.
    if let Some(p) = ui.data(|d| d.get_temp::<PendingName>(pending_id()))
        && p.doc == doc.id
        && p.what != doc.selection
    {
        ui.data_mut(|d| {
            d.remove::<PendingName>(pending_id());
            d.remove::<String>(p.field);
        });
        apply_name(doc, &p.what, &p.to);
    }
    match doc.selection.clone() {
        Selection::Job => job(ui, doc, m),
        Selection::Variables => variables::show(ui, doc, m, None),
        Selection::Variable(name) => variables::show(ui, doc, m, Some(&name)),
        Selection::Models => group(
            ui,
            "Models",
            "The design files this job machines. Each setup chooses which it includes. \
             Right-click Models in the tree to add more.",
            doc.job
                .models
                .is_empty()
                .then_some((Icon::Upload, "No models yet", "Add models…")),
            || actions.push(PropAction::AddModels(None)),
        ),
        Selection::Model(name) => parts::model(ui, doc, m, &name, &mut actions),
        Selection::Stocks => {
            let mut add = false;
            group(
                ui,
                "Stocks",
                "Blocks of material, in the models' own coordinates. Setups that turn the \
                 part over see the same block from the other side.",
                doc.job
                    .stocks
                    .is_empty()
                    .then_some((Icon::Plus, "No stock yet", "New stock")),
                || add = true,
            );
            if add {
                doc.add_stock();
            }
        }
        Selection::Stock(name) => lit = stock::stock(ui, doc, m, &name),
        Selection::Setups => {
            let mut add = false;
            group(
                ui,
                "Setups",
                "Each setup holds the part one way on the machine, and runs from its own \
                 stock. Right-click a setup to generate it or add operations.",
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
        Selection::Setup(name) => fixture = setup::show(ui, doc, m, &name, picks, &mut actions),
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
            let mut add = false;
            group(
                ui,
                "Outputs",
                "The job's NC programs: one for each machine, each with its post, its folder and \
                 the setups it writes. Right-click Outputs in the tree to add one.",
                doc.job.outputs.is_empty().then_some((
                    Icon::Plus,
                    "No NC programs yet",
                    "Add NC program",
                )),
                || add = true,
            );
            if add {
                doc.add_output();
            }
            if !doc.job.outputs.is_empty() {
                ui.add_space(theme::SPACE_3);
                if widgets::button(ui, Variant::Secondary, Size::Sm, None, "Post all")
                    .on_hover_text("writes every NC program's programs, each into its folder")
                    .clicked()
                {
                    actions.push(PropAction::PostAll);
                }
            }
        }
        Selection::Output(name) => output::show(ui, doc, &name, libraries, &mut actions),
    }
    Panel {
        actions,
        operation_tab,
        lit,
        fixture,
    }
}

/// A group in the tree: what it holds, and, when it holds nothing, the way to
/// start it.
fn group(
    ui: &mut egui::Ui,
    title: &str,
    about: &str,
    empty: Option<(Icon, &str, &str)>,
    mut add: impl FnMut(),
) {
    ui.label(widgets::section_label(title));
    ui.add_space(theme::SPACE_2);
    hint(ui, about);
    if let Some((icon, what, button)) = empty {
        widgets::empty_state(ui, icon, what, "", |ui| {
            if widgets::button(ui, Variant::Secondary, Size::Sm, Some(Icon::Plus), button).clicked()
            {
                add();
            }
        });
    }
}

/// A name typed into a field that has it still, and what it renames.
#[derive(Clone)]
struct PendingName {
    doc: DocId,
    field: egui::Id,
    what: Selection,
    to: String,
}

fn pending_id() -> egui::Id {
    egui::Id::new("pending-name")
}

/// Rename `what` of `doc` to `to`, saying why not if it cannot be.
fn apply_name(doc: &mut Document, what: &Selection, to: &str) {
    let r = match what {
        Selection::Variable(name) => doc.rename_variable(name, to),
        Selection::Model(name) => doc.rename_model(name, to),
        Selection::Stock(name) => doc.rename_stock(name, to),
        Selection::Setup(name) => doc.rename_setup(name, to),
        Selection::Operation(setup, index) => doc.rename_operation(setup, *index, to),
        Selection::Output(name) => doc.rename_output(name, to),
        _ => return,
    };
    renamed(doc, r);
}

/// The top of an entity's panel: what it is, and its name, applied when editing
/// finishes. The new name, if it changed.
fn header(
    ui: &mut egui::Ui,
    kind: &str,
    id: egui::Id,
    current: &str,
    (doc, what): (DocId, Selection),
) -> Option<String> {
    ui.label(widgets::section_label(kind));
    ui.add_space(theme::SPACE_2);
    let mut rename = None;
    form(ui, id.with("header"), |ui| {
        rename = widgets::row(ui, &app::NAME, |ui| {
            name_field(ui, id.with("name"), current, (doc, what), 200.0)
        });
    });
    rename
}

/// A name, applied when editing finishes: the new one, if it changed. Editing
/// finishes when the field is left, however it is left: while it is typed in,
/// it is noted as pending ([`PendingName`]), so choosing something else in the
/// tree, which takes this field away before it can say it was left, applies it
/// all the same. The field is `width` wide.
fn name_field(
    ui: &mut egui::Ui,
    id: egui::Id,
    current: &str,
    (doc, what): (DocId, Selection),
    width: f32,
) -> Option<String> {
    let mut buffer = ui
        .data(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| current.to_string());
    // Sized, so a form's grid gives it the room it asks for.
    let r = ui.add_sized(
        egui::vec2(width, ui.spacing().interact_size.y),
        egui::TextEdit::singleline(&mut buffer)
            .id(id)
            .desired_width(width),
    );
    let pending = ui
        .data(|d| d.get_temp::<PendingName>(pending_id()))
        .is_some_and(|p| p.field == id);
    if r.lost_focus() || (pending && !r.has_focus()) {
        ui.data_mut(|d| {
            d.remove::<String>(id);
            d.remove::<PendingName>(pending_id());
        });
        return (buffer.trim() != current).then_some(buffer);
    }
    if r.has_focus() {
        ui.data_mut(|d| {
            d.insert_temp(
                pending_id(),
                PendingName {
                    doc,
                    field: id,
                    what,
                    to: buffer.clone(),
                },
            );
            d.insert_temp(id, buffer);
        });
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
    }
    None
}

/// Why setup `name` cannot be generated, if it cannot: the tree's dot says it
/// cannot, and this says why.
fn cannot_generate(ui: &mut egui::Ui, doc: &Document, name: &str) {
    if let Some(why) = doc.cannot_generate(name, None) {
        widgets::diagnostic(ui, widgets::Level::Warn, &why, |_| {});
        ui.add_space(theme::SPACE_3);
    }
}

fn job(ui: &mut egui::Ui, doc: &mut Document, m: Measure) {
    ui.label(widgets::section_label("Job"));
    ui.add_space(theme::SPACE_2);
    // A job of metal starts at a metal's tolerance, and goes back to it.
    let new = camcraft_core::job::Job {
        tolerance: doc.job.starting_tolerance(),
        ..camcraft_core::job::Job::default()
    };
    let metal = doc.job.has_metal_stock();
    let unit_before = doc.job.unit;
    let mut d = Defaults::of(&doc.job, &new);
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
            m.length_field(ui, &mut doc.job.tolerance, 0.001, 10.0, "");
            if metal {
                hint(ui, "a metal's default");
            }
        });
        d.row(
            ui,
            &crate::help::topics::variables::JOB_UNIT,
            "unit",
            |ui| {
                widgets::segmented(
                    ui,
                    &mut doc.job.unit,
                    &[(LengthUnit::Mm, "mm"), (LengthUnit::Inch, "inch")],
                );
            },
        );
    });
    d.apply(&mut doc.job);
    // The log says what the formulas' bare numbers now mean.
    if doc.job.unit != unit_before {
        doc.say_unit_changed();
    }
    if doc.job.tolerance < 0.001 {
        doc.job.tolerance = 0.001;
    }

    ui.add_space(theme::SPACE_4);
    let used = doc.used_tools();
    widgets::card(
        ui,
        Some("Tools in this job"),
        |_| {},
        |ui| {
            if doc.job.tools.is_empty() {
                hint(ui, "None yet: an operation's Select tool brings one in.");
            }
            egui::Grid::new("job-tools")
                .num_columns(4)
                .spacing([theme::SPACE_3, theme::ROW_GAP])
                .show(ui, |ui| {
                    for (name, t) in &doc.job.tools {
                        widgets::tag(ui, &format!("T{}", t.number));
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
                            hint(ui, "unused; dropped on save");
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
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    /// No tools nor machines of the person's nor System ones to follow or
    /// choose from: these tests are not about them.
    fn no_machines() -> Libraries<'static> {
        static NONE: std::collections::BTreeMap<String, camcraft_core::job::Machine> =
            std::collections::BTreeMap::new();
        Libraries {
            tools: None,
            machines: Some(&NONE),
            system_machines: &[],
        }
    }

    /// A name typed into a setup's field, and then another thing chosen in the
    /// tree before the field is left: the name is kept, though the field is gone
    /// before it could say it was left.
    #[test]
    fn a_name_typed_is_kept_when_something_else_is_chosen() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/rail-jig.camcraft");
        let job = camcraft_session::read_job(&path).unwrap();
        let mut doc = Document::opened(1, Some(path), job);
        doc.selection = Selection::Setup("top".into());
        // The fonts the panel uses take a frame to arrive.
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
                );
            },
            doc,
        );
        h.run();
        let field = |h: &Harness<'_, Document>| {
            h.get_by(|n| {
                n.role() == egui::accesskit::Role::TextInput && n.value().as_deref() == Some("top")
            })
            .focus();
        };
        field(&h);
        h.run();
        h.get_by_role(egui::accesskit::Role::TextInput)
            .type_text(" side");
        h.run();
        // The tree, drawn first, chooses something else.
        h.state_mut().selection = Selection::Job;
        h.run();
        assert_eq!(h.state().job.setups[0].name, "top side");
    }

    /// Every input of every operation tab, for every strategy, is bound to a
    /// setting there is. Drawn at an operation's defaults, none shows as
    /// changed; drawn with its optional groups given, every setting the tabs
    /// ask about names one of an operation's, so none is mistyped.
    #[test]
    fn every_operation_input_is_bound_to_a_setting() {
        use crate::ui::defaults::ASKED;
        use camcraft_core::job::{Finishing, Leads, Tabs, ToolSpec};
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
            doc.selection = Selection::Operation(setup.clone(), i);
            for k in 0..5 {
                tab(&mut h, k);
                assert_eq!(resets(&h), 0, "{name}, tab {k}: changed at its defaults");
            }
            // Its optional groups given, so their settings are drawn too.
            let op = h.state_mut().operation_mut(&setup, i).unwrap();
            op.passes.tabs = Some(Tabs::default());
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

    /// Every row of every operation tab, for every strategy, is its setting's
    /// entry's ([`camcraft_core::job::entries`]): shown by a label and help
    /// the entry has, on the tab it says, saying what a value left out is as
    /// it says, with the help saying the rule a value left out is worked out
    /// by. Each of a declared strategy's settings the entries show is drawn.
    #[test]
    fn every_operation_row_is_its_settings_entry() {
        use camcraft_core::job::entries::{self, UNDECLARED};
        let mut wrong: Vec<String> = Vec::new();
        let mut drawn: std::collections::BTreeSet<(String, &'static str)> =
            std::collections::BTreeSet::new();
        for (name, op, k, rows) in operation_rows() {
            let declared = !UNDECLARED.contains(&name.as_str());
            for row in rows {
                for path in row.path.split(',') {
                    let Some(entry) = entries::of(path, &name) else {
                        if declared
                            || entries::all().any(|e| e.path == path && e.of_every_operation())
                        {
                            wrong.push(format!(
                                "{name}: `{path}` (\"{}\") has no entry: declare it in \
                                 camcraft-core's job/entries/",
                                row.label
                            ));
                        }
                        continue;
                    };
                    drawn.insert((name.clone(), entry.path));
                    let shown = entry.shown().find(|s| {
                        s.label == row.label
                            && crate::help::topics::named(s.help).is_some_and(|t| {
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
        // Each of a declared strategy's own settings with a row is drawn: those
        // every operation has are drawn only where its strategy reads them.
        for name in crate::browser::operation_groups()
            .into_iter()
            .flat_map(|(_, sections)| sections.into_iter().flatten())
            .map(|(_, s)| s.name().to_string())
            .filter(|n| !UNDECLARED.contains(&n.as_str()))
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
                && !crate::help::topics::named(first.help).is_some_and(|t| t.text.contains(rule))
            {
                wrong.push(format!(
                    "`{}`'s help {} does not say what a value left out is, \"{rule}\": say it \
                     in its topic in help/topics/",
                    e.path, first.help
                ));
            }
            for s in e.shown() {
                match crate::help::topics::named(s.help) {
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
        camcraft_core::job::Operation,
        usize,
        Vec<crate::ui::defaults::Row>,
    )> {
        use crate::ui::defaults::ROWS;
        use camcraft_core::job::{Finishing, Leads, StrategySpec, Tabs, ToolSpec};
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
                doc.selection = Selection::Operation(setup.clone(), i);
                let op = h.state_mut().operation_mut(&setup, i).unwrap();
                if more {
                    op.passes.tabs = Some(Tabs::default());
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
        crate::ui::defaults::ASKED.with(|a| {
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
        use crate::ui::defaults::ASKED;
        use camcraft_core::job::{FixedBox, Preset, StockSpec, ToolKind, ToolSpec};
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
        let stock = h.state().job.stocks[0].name.clone();
        for (what, selection, tab) in [
            (
                "setup's parts",
                Selection::Setup(setup.clone()),
                Some(0_usize),
            ),
            ("setup's position", Selection::Setup(setup.clone()), Some(1)),
            ("NC program", Selection::Output("masso".into()), None),
            ("Outputs", Selection::Outputs, None),
            ("stock", Selection::Stock(stock.clone()), None),
            ("model", Selection::Model("p".into()), None),
            ("job", Selection::Job, None),
        ] {
            h.state_mut().selection = selection;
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
            let o = doc.output_mut("masso").unwrap();
            assert!(o.includes(&second), "a new setup, where every setup is");
            o.setups[0].operations = Some(Vec::new());
            o.setups[1].wcs = 55;
            o.setups[1].file = Some("second_side".into());
            doc.selection = Selection::Output("masso".into());
        }
        ASKED.with(|a| a.borrow_mut().clear());
        h.run();
        h.run();
        assert_eq!(resets(&h), 2, "its work offset and file name, changed");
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
        h.state_mut().selection = Selection::Stock(stock.clone());

        // A box of its own size: what a fixed box starts as, for the models.
        h.state_mut().selection = Selection::Stock(stock);
        h.state_mut().job.stocks[0].spec = StockSpec::FixedBox(FixedBox::centred([1.0; 3]));
        h.run();
        h.run();
        let wrong = no_such_settings();
        assert!(wrong.is_empty(), "no such setting: {wrong:?}");

        // A sheet, turning its parts by a step, so the step's row is drawn
        // too: nothing changed as a new one starts, every row a setting. No
        // worker arranges it here, so its drawing spins as it waits: a few
        // frames are drawn, not as many as it takes to stop.
        use camcraft_core::job::{Arranged, Rotation, SheetPart};
        let mut sheet = Arranged::new([2440.0, 1220.0, 18.0]);
        sheet.parts = vec![SheetPart::of("p")];
        h.state_mut().job.stocks[0].spec = StockSpec::Arranged(sheet.clone());
        h.run_steps(4);
        // Its kind is not one: a job file must give it, so it has no
        // default to go back to.
        assert_eq!(resets(&h), 0, "a sheet: changed as new");
        sheet.rotation = Rotation::Step(15.0);
        h.state_mut().job.stocks[0].spec = StockSpec::Arranged(sheet.clone());
        ASKED.with(|a| a.borrow_mut().clear());
        h.run_steps(4);
        let wrong = no_such_settings();
        assert!(wrong.is_empty(), "no such setting: {wrong:?}");
        // Its part of several copies, with a grain of its own by a step, so
        // that step's row is drawn too: its copies, its grain and its step
        // each changed, every row a setting.
        sheet.parts[0].copies = 4;
        sheet.parts[0].rotation = Some(Rotation::Step(30.0));
        h.state_mut().job.stocks[0].spec = StockSpec::Arranged(sheet);
        ASKED.with(|a| a.borrow_mut().clear());
        h.run_steps(4);
        let wrong = no_such_settings();
        assert!(wrong.is_empty(), "no such setting: {wrong:?}");
        let asked: Vec<String> =
            ASKED.with(|a| a.borrow().iter().map(|(_, p, _)| p.clone()).collect());
        for path in [
            "parts.0.copies",
            "parts.0.rotation",
            "parts.0.rotation.step",
        ] {
            assert!(
                asked.iter().any(|p| p == path),
                "{path} not drawn: {asked:?}"
            );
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
        use camcraft_core::job::StrategySpec;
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
        doc.selection = Selection::Operation(setup.clone(), i);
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
        use camcraft_core::job::{StrategySpec, SurfaceAction};
        use std::cell::RefCell;
        use std::rc::Rc;
        let (mut doc, setup) = crate::document::with_plate();
        let i = doc
            .add_operation(&setup, StrategySpec::Parallel { angle: 0.0 })
            .unwrap();
        doc.selection = Selection::Operation(setup.clone(), i);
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
                    let panel = show(ui, doc, Measure::Metric, picks, &no_machines());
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
