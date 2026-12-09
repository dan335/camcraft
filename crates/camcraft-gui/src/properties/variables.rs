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

use super::renamed;
use crate::document::{Asking, Document, Selection, variable_text};
use crate::help::Help;
use crate::help::topics::variables as topics;
use crate::ui::field;
use crate::ui::formulas::amount_text;
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::widgets::{self, Icon, Size, Variant, hint};

/// The least and most a name's field is wide: as wide as the longest name,
/// between these.
const NAME_WIDTH: std::ops::RangeInclusive<f32> = 64.0..=160.0;

/// How wide `text` is drawn in `ui`, on one line.
fn wide(ui: &egui::Ui, text: impl Into<egui::WidgetText>) -> f32 {
    text.into()
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Body,
        )
        .size()
        .x
}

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
    // The name as wide as the widest, the remove button at the end, and the
    // formula all the row has left between them, growing with the panel: a
    // formula is read, not a number. What it comes to is under it, or why it
    // cannot be worked out. Each row is laid from its two ends, so the formula
    // takes what is left of it as it is drawn, and never more.
    let pad = 2.0 * ui.spacing().button_padding.x + theme::SPACE_3;
    let name_width = doc
        .job
        .variables
        .keys()
        .map(|n| wide(ui, n.as_str()) + pad)
        .fold(*NAME_WIDTH.start(), f32::max)
        .min(*NAME_WIDTH.end());
    let height = ui.spacing().interact_size.y;
    // Lined up under the formula: past the name and the gap after it.
    let indent = name_width + ui.spacing().item_spacing.x;
    if !doc.job.variables.is_empty() {
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(name_width, height),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(name_width);
                    ui.label(widgets::section_label(topics::NAME.title))
                        .help(&topics::NAME);
                },
            );
            ui.label(widgets::section_label(topics::FORMULA.title))
                .help(&topics::FORMULA);
        });
        ui.add_space(theme::ROW_GAP);
        let rows: Vec<(String, String)> = doc
            .job
            .variables
            .iter()
            .map(|(n, v)| (n.clone(), variable_text(v)))
            .collect();
        for (name, text) in rows {
            let on = selected == Some(name.as_str());
            let id = ui.id().with(("variable", &name));
            let name_id = id.with("name");
            let fault = values.get(&name).and_then(|v| v.as_ref().err());
            ui.horizontal(|ui| {
                // Its name: the focus in it selects it; asked from the tree,
                // it takes the focus.
                if rename.as_deref() == Some(name.as_str()) {
                    ui.memory_mut(|mem| mem.request_focus(name_id));
                    ui.data_mut(|d| d.remove::<String>(rename_id()));
                }
                // A name another variable has, or that no formula could
                // read, is refused in the field, which says why.
                let mut to = None;
                ui.add(
                    field::checked(&name, |typed| match doc.variable_name_fault(&name, typed) {
                        Some(why) => Err(why),
                        None => {
                            to = Some(typed.to_string());
                            Ok(())
                        }
                    })
                    .id(name_id)
                    .width(name_width),
                );
                if ui.memory(|mem| mem.has_focus(name_id)) && !on {
                    actions.push(Action::Select(name.clone()));
                }
                if let Some(to) = to {
                    actions.push(Action::Rename(name.clone(), to));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::icon_button(ui, Icon::X, "delete the variable").clicked() {
                        actions.push(Action::Delete(name.clone()));
                    }
                    // Its number or formula, applied as typed, in all the
                    // room left between its name and the remove button.
                    // While it is typed into, the field shows what was
                    // typed, not what the job made of it: a number is kept
                    // as the number it is and a formula without the spaces
                    // round it, so "10." read back is "10", and the point
                    // would be gone before the "25" after it.
                    let formula_id = id.with("formula");
                    let mut buffer = ui
                        .data(|d| d.get_temp::<String>(formula_id))
                        .unwrap_or_else(|| text.clone());
                    let color = match fault {
                        Some(_) => widgets::Level::Err.color(),
                        None if on => theme::egui_color(theme::accent()),
                        None => theme::egui_color(theme::text_1()),
                    };
                    let width = ui.available_width().max(widgets::FORMULA_LEAST);
                    // Written as it is typed until a variable's value has a
                    // field of its own in `ui::field`, as the formulas will.
                    #[allow(clippy::disallowed_methods)]
                    let field = ui
                        .add_sized(
                            egui::vec2(width, height),
                            egui::TextEdit::singleline(&mut buffer)
                                .id(formula_id)
                                .font(egui::TextStyle::Monospace)
                                .text_color(color)
                                .desired_width(width),
                        )
                        .help(&topics::FORMULA);
                    if field.gained_focus() && !on {
                        actions.push(Action::Select(name.clone()));
                    }
                    if field.changed() {
                        actions.push(Action::Set(name.clone(), buffer.clone()));
                    }
                    if field.has_focus() {
                        ui.data_mut(|d| d.insert_temp(formula_id, buffer));
                    } else {
                        ui.data_mut(|d| d.remove::<String>(formula_id));
                    }
                });
            });
            // Under its formula: what it comes to, or what is wrong with it,
            // in red.
            ui.horizontal(|ui| {
                ui.add_space(indent);
                ui.vertical(|ui| {
                    if let Some(Ok(a)) = values.get(&name) {
                        ui.label(
                            widgets::hint_text(format!("comes to {}", amount_text(*a, m)))
                                .size(theme::TEXT_SM),
                        )
                        .help(&topics::VALUE);
                    }
                    if let Some(why) = fault {
                        ui.add(egui::Label::new(widgets::error_text(why)).wrap());
                    }
                });
            });
            ui.add_space(theme::ROW_GAP);
        }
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
