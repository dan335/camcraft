//! The job's variables, all of them in one table to edit in place: each one's
//! name, its number or formula, what it comes to, and a way to delete it; the
//! one selected in the tree in the focus, and the one in focus selected
//! ([decision 0078]).
//!
//! A name is checked as it is typed and applied when its field is left, every
//! formula that reads it renamed with it. A number or formula is applied as it
//! is typed, and what it comes to follows. Deleting one that formulas read
//! asks first, naming them ([`Document::ask_delete_variable`]).
//!
//! [decision 0078]: ../../../../docs/decisions/0078-variables-and-the-jobs-unit.md

use eframe::egui;

use super::{name_field, renamed};
use crate::document::{Asking, Document, Selection, variable_text};
use crate::help::Help;
use crate::help::topics::variables as topics;
use crate::ui::formulas::amount_text;
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::widgets::{self, Icon, Size, Variant, hint};

/// How wide a name's field is: as long a name as a person gives one, in
/// view.
const NAME_WIDTH: f32 = 112.0;

/// How wide a number or formula's field is.
const FORMULA_WIDTH: f32 = 150.0;

/// Where the name of the variable to rename next is kept: asked for from the
/// tree's menu, its field takes the focus when the panel is next drawn.
fn rename_id() -> egui::Id {
    egui::Id::new("rename-variable")
}

/// Ask for variable `name`'s name field to take the focus when its panel is
/// next drawn, to be typed over.
pub fn rename_next(ctx: &egui::Context, name: &str) {
    ctx.data_mut(|d| d.insert_temp(rename_id(), name.to_string()));
}

/// The job's variables, `selected` the one in the tree, values shown in `m`.
pub(super) fn show(ui: &mut egui::Ui, doc: &mut Document, m: Measure, selected: Option<&str>) {
    ui.label(widgets::section_label("Variables"))
        .help(&topics::VARIABLES);
    ui.add_space(theme::SPACE_2);
    hint(
        ui,
        "Names any number field can read in a formula, such as stock_height or \
         (stock_height - 1.2) / 2. Right-click Variables in the tree to add one.",
    );
    ui.add_space(theme::SPACE_3);
    let values = doc.job.variable_values();
    let rename = ui.data(|d| d.get_temp::<String>(rename_id()));
    let mut actions: Vec<Action> = Vec::new();
    if !doc.job.variables.is_empty() {
        egui::Grid::new("variables")
            .num_columns(4)
            .spacing([theme::SPACE_3, theme::ROW_GAP])
            .show(ui, |ui| {
                ui.label(widgets::section_label(topics::NAME.title))
                    .help(&topics::NAME);
                ui.label(widgets::section_label(topics::FORMULA.title))
                    .help(&topics::FORMULA);
                ui.label(widgets::section_label(topics::VALUE.title))
                    .help(&topics::VALUE);
                ui.label("");
                ui.end_row();
                let rows: Vec<(String, String)> = doc
                    .job
                    .variables
                    .iter()
                    .map(|(n, v)| (n.clone(), variable_text(v)))
                    .collect();
                for (name, text) in rows {
                    let on = selected == Some(name.as_str());
                    let id = ui.id().with(("variable", &name));
                    let what = Selection::Variable(name.clone());
                    // Its name: the focus in it selects it; asked from the
                    // tree, it takes the focus.
                    let name_id = id.with("name");
                    if rename.as_deref() == Some(name.as_str()) {
                        ui.memory_mut(|mem| mem.request_focus(name_id));
                        ui.data_mut(|d| d.remove::<String>(rename_id()));
                    }
                    let to = name_field(ui, name_id, &name, (doc.id, what.clone()), NAME_WIDTH);
                    let typed = ui.data(|d| d.get_temp::<String>(name_id));
                    if ui.memory(|mem| mem.has_focus(name_id)) && !on {
                        actions.push(Action::Select(name.clone()));
                    }
                    if let Some(to) = to {
                        actions.push(Action::Rename(name.clone(), to));
                    }
                    // Its number or formula, applied as typed.
                    let mut buffer = text;
                    let fault = values.get(&name).and_then(|v| v.as_ref().err());
                    let color = match fault {
                        Some(_) => widgets::Level::Err.color(),
                        None if on => theme::egui_color(theme::accent()),
                        None => theme::egui_color(theme::text_1()),
                    };
                    let field = ui
                        .add_sized(
                            egui::vec2(FORMULA_WIDTH, ui.spacing().interact_size.y),
                            egui::TextEdit::singleline(&mut buffer)
                                .id(id.with("formula"))
                                .font(egui::TextStyle::Monospace)
                                .text_color(color)
                                .desired_width(FORMULA_WIDTH),
                        )
                        .help(&topics::FORMULA);
                    if field.gained_focus() && !on {
                        actions.push(Action::Select(name.clone()));
                    }
                    if field.changed() {
                        actions.push(Action::Set(name.clone(), buffer));
                    }
                    match values.get(&name) {
                        Some(Ok(a)) => {
                            ui.label(widgets::mono(amount_text(*a, m), theme::TEXT_SM));
                        }
                        _ => {
                            ui.label(widgets::error_text("cannot be worked out"));
                        }
                    }
                    if widgets::icon_button(ui, Icon::X, "delete the variable").clicked() {
                        actions.push(Action::Delete(name.clone()));
                    }
                    ui.end_row();
                    // What is wrong with it, in red, beside its row: its name
                    // as typed, then its formula.
                    let name_fault = typed
                        .as_deref()
                        .and_then(|t| doc.variable_name_fault(&name, t));
                    for why in name_fault.iter().chain(fault) {
                        ui.label("");
                        ui.add(egui::Label::new(widgets::error_text(why)).wrap());
                        ui.end_row();
                    }
                }
            });
        ui.add_space(theme::SPACE_3);
    }
    if widgets::button(
        ui,
        Variant::Secondary,
        Size::Sm,
        Some(Icon::Plus),
        "Add variable",
    )
    .on_hover_text("a new variable, at nought, to name and give a number or formula")
    .clicked()
    {
        actions.push(Action::Add);
    }
    for action in actions {
        match action {
            Action::Add => {
                let name = doc.add_variable();
                rename_next(ui.ctx(), &name);
            }
            Action::Select(name) => doc.selection = Selection::Variable(name),
            Action::Rename(from, to) => {
                let r = doc.rename_variable(&from, &to);
                renamed(doc, r);
            }
            Action::Set(name, text) => doc.set_variable(&name, &text),
            Action::Delete(name) => doc.ask_delete_variable(&name),
        }
    }
}

/// What the table asked for, done once it is drawn.
enum Action {
    Add,
    Select(String),
    Rename(String, String),
    Set(String, String),
    Delete(String),
}

/// The question `doc` waits on, if any, over everything: delete a variable
/// formulas read? Answered, it is done or dropped.
pub(super) fn asking(ctx: &egui::Context, doc: &mut Document) {
    let Some(Asking::DeleteVariable { name, readers }) = doc.asking.clone() else {
        return;
    };
    let mut answer: Option<bool> = None;
    let modal = egui::Modal::new(egui::Id::new("delete-variable")).show(ctx, |ui| {
        ui.set_width(420.0);
        widgets::dialog(
            ui,
            &format!("Delete variable {name}?"),
            |ui| {
                ui.label(
                    "These formulas read it. Without it they cannot be worked out, and their \
                     settings keep the numbers they last came to:",
                );
                ui.add_space(theme::SPACE_2);
                for r in &readers {
                    ui.label(widgets::mono(r, theme::TEXT_SM));
                }
            },
            |ui| {
                if widgets::button(ui, Variant::Danger, Size::Md, None, "Delete").clicked() {
                    answer = Some(true);
                }
                if widgets::button(ui, Variant::Ghost, Size::Md, None, "Cancel").clicked() {
                    answer = Some(false);
                }
            },
        );
    });
    if answer.is_none() && modal.should_close() {
        answer = Some(false);
    }
    if let Some(delete) = answer {
        doc.asking = None;
        if delete {
            doc.delete_variable(&name);
        }
    }
}
