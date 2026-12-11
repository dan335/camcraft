//! The job's variables, all of them in one table to edit in place: each one's
//! name, its number or formula, what it comes to, and a way to delete it; the
//! one selected in the tree in the focus, and the one in focus selected
//! ([decision 0078]).
//!
//! Its name and its value are fields as every other is ([`field::checked`]):
//! what is typed is taken on Enter or as the field is left. A name is
//! refused where another variable has it or no formula could read it, and
//! taken, every formula that reads it is renamed with it. A value is plain
//! arithmetic, its number, or a formula, which opens its field wide with the
//! names it may read listed under it and what it comes to; one that cannot be
//! worked out is refused and says why. Under each row is what it comes to and
//! how many formulas read it, which on hover. Tab goes from a name to its
//! value to the next name, and on to Add variable. Deleting one that formulas
//! read asks first, naming them ([`Document::ask_delete_variable`]).
//!
//! [decision 0078]: ../../../../docs/decisions/0078-variables-and-the-jobs-unit.md

use std::rc::Rc;

use eframe::egui;

use super::renamed;
use crate::document::{Asking, Document, Selection, variable_text};
use crate::help::Help;
use crate::help::topics::variables as topics;
use crate::ui::field::{self, formula, formula::Live, formula::Reads};
use crate::ui::formulas::{variable_amount_text, variable_reads};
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
        "A variable is a named number, for example stock_height, that any number field \
         can use in a formula, for example (stock_height - 1.2) / 2. Right-click a field \
         to make one from its value.",
    );
    ui.add_space(theme::SPACE_3);
    let values = doc.job.variable_values();
    // How formulas read each: a plain number all read as a length is shown
    // as one.
    let readings = doc.job.variable_readings();
    let rename = ui.data(|d| d.get_temp::<String>(rename_id()));
    let mut actions: Vec<Action> = Vec::new();
    // The name as wide as the widest, the remove button at the end, and the
    // value all the row has left between them, growing with the panel: a
    // formula is read, not a number. What it comes to is under it, or why it
    // cannot be worked out, and how many formulas read it.
    let pad = 2.0 * ui.spacing().button_padding.x + theme::SPACE_3;
    let name_width = doc
        .job
        .variables
        .keys()
        .map(|n| wide(ui, n.as_str()) + pad)
        .fold(*NAME_WIDTH.start(), f32::max)
        .min(*NAME_WIDTH.end());
    let height = ui.spacing().interact_size.y;
    let gap = ui.spacing().item_spacing.x;
    // Lined up under the value: past the name and the gap after it.
    let indent = name_width + gap;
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
            let value_id = id.with("value");
            let fault = values.get(&name).and_then(|v| v.as_ref().err());
            let reads = Rc::new(variable_reads(&doc.job, &values, &name, m));
            let readers = doc.readers_of_variable(&name);
            let reading = readings.get(&name).copied();
            ui.horizontal(|ui| {
                // Its name: the keyboard in it selects it; asked from the
                // tree, it takes the keyboard.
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
                if let Some(to) = to {
                    actions.push(Action::Rename(name.clone(), to));
                }
                // Its number or formula, in all the room left between its
                // name and the remove button, which Tab passes by: taken as
                // any field's is, plain arithmetic as its number, a formula
                // only where it can be worked out.
                let aside = height + gap;
                let width = (ui.available_width() - aside).max(*NAME_WIDTH.start());
                let doc = &*doc;
                let mut set = None;
                let live = |t: &str| match value_fault(&name, t, &reads) {
                    Some(why) => Live::Cannot(why),
                    None => match doc.try_variable(&name, t) {
                        Ok(a) => Live::Comes(variable_amount_text(&doc.job, reading, a, m)),
                        Err(why) => Live::Cannot(why),
                    },
                };
                ui.add(
                    field::checked(&text, |typed| {
                        if let Some(why) = value_fault(&name, typed, &reads) {
                            return Err(why);
                        }
                        doc.try_variable(&name, typed)?;
                        set = Some(typed.to_string());
                        Ok(())
                    })
                    .formula(Rc::clone(&reads), live)
                    .font(egui::FontId::monospace(theme::TEXT_SM + 1.0))
                    .id(value_id)
                    .width(width),
                )
                .help(&topics::FORMULA);
                if let Some(set) = set {
                    actions.push(Action::Set(name.clone(), set));
                }
                if widgets::aside_icon_button(ui, Icon::X, "delete the variable").clicked() {
                    actions.push(Action::Delete(name.clone()));
                }
                let typing = ui.memory(|mem| mem.has_focus(name_id) || mem.has_focus(value_id));
                if typing && !on {
                    actions.push(Action::Select(name.clone()));
                }
            });
            // Under its value: what it comes to, or what is wrong with it, in
            // red; and how many formulas read it, which on hover.
            ui.horizontal(|ui| {
                ui.add_space(indent);
                ui.vertical(|ui| {
                    if let Some(Ok(a)) = values.get(&name) {
                        let read = match readers.len() {
                            0 => "no formula reads it".to_string(),
                            1 => "read by 1 formula".to_string(),
                            n => format!("read by {n} formulas"),
                        };
                        let r = ui
                            .label(
                                widgets::hint_text(format!(
                                    "comes to {}  ·  {read}",
                                    variable_amount_text(&doc.job, reading, *a, m)
                                ))
                                .size(theme::TEXT_SM),
                            )
                            .help(&topics::VALUE);
                        if !readers.is_empty() {
                            r.on_hover_ui(|ui| {
                                ui.label(widgets::section_label("Read by"));
                                for reader in &readers {
                                    ui.label(widgets::mono(reader, theme::TEXT_SM));
                                }
                            });
                        }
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
    // Reached by Tab after the last value; the new variable's name takes the
    // keyboard.
    if widgets::button(
        ui,
        Variant::Secondary,
        Size::Sm,
        Some(Icon::Plus),
        "Add variable",
    )
    .on_hover_text("a new variable set to 0, to name and give a number or formula")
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
            Action::Select(name) => doc.select(Selection::Variable(name)),
            Action::Rename(from, to) => {
                let r = doc.rename_variable(&from, &to);
                renamed(doc, r);
            }
            Action::Set(name, text) => doc.set_variable(&name, &text),
            Action::Delete(name) => doc.ask_delete_variable(&name),
        }
    }
}

/// Why `text` cannot be variable `name`'s value, the job's other variables
/// as `reads` has them: as [`formula::value_fault`], or it reads itself.
fn value_fault(name: &str, text: &str, reads: &Reads) -> Option<String> {
    let own = camcraft_core::job::expr::Expr::parse(&text.replace('\u{2212}', "-"))
        .is_ok_and(|e| e.names().iter().any(|(n, _)| *n == name));
    if own {
        return Some(format!("'{name}' cannot read itself"));
    }
    formula::value_fault(text, reads)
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
                    "These formulas use it. Without it they can't be worked out, and their \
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
