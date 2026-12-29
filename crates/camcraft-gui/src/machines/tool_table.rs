//! A machine's tool table, as its Tools tab edits it: which cutter is loaded
//! under each T number ([decision 0132]). A tool is added from the tool
//! library, given another number, put in place of another, or taken out.
//!
//! Nothing here is reached from a job: a job types numbers of its own and
//! never changes the machine.
//!
//! [decision 0132]: ../../../../docs/decisions/0132-tool-numbers-are-the-machines.md

use std::collections::{BTreeMap, HashMap};

use camcraft_job::limits::output::TOOL_NUMBER;
use camcraft_job::quantity::Quantity;
use camcraft_job::{Machine, TableTool, ToolSpec};
use camcraft_session::library::{Folder, folder_label};
use eframe::egui;

use crate::tools::drawing::kind_name;
use crate::tools::list::{Column, Filters, Listed, Order, ROW, tool_cell};
use crate::tools::table::column_header;
use camcraft_ui::field;
use camcraft_ui::help::Help as _;
use camcraft_ui::help::topics::machine as topics;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Icon, Size, Variant, hint};

/// A machine's tool table: the cutter held under each number.
type Table = BTreeMap<u32, TableTool>;

/// What the Tools tab asks of the app: a tool of the tool library for the
/// machine's table, under this number in place of the one there, or, for
/// none, under the next one.
pub type ToolWanted = Option<u32>;

/// The tool under `from` in `table` is now `to`. A tool that `to` had takes
/// `from`, so that none is lost. Nothing where `from` holds no tool.
pub fn renumber(table: &mut Table, from: u32, to: u32) {
    if let Some(tool) = table.remove(&from)
        && let Some(other) = table.insert(to, tool)
    {
        table.insert(from, other);
    }
}

/// Put `tool` in `table` under `under`, or, for none, one above its highest
/// number: a gap is often a place in the changer kept empty for a reason.
/// The number it has; refused where the table has that library tool already.
pub fn load(table: &mut Table, under: Option<u32>, tool: TableTool) -> Result<u32, String> {
    let there = table
        .iter()
        .find(|(n, held)| held.id.is_some() && held.id == tool.id && Some(**n) != under);
    if let Some((n, _)) = there {
        return Err(format!(
            "'{}' is already T{n} on this machine. To move it, type its new number there.",
            tool.name
        ));
    }
    let number = under.unwrap_or_else(|| {
        let highest = table.keys().next_back().copied().unwrap_or(0);
        highest.saturating_add(1)
    });
    table.insert(number, tool);
    Ok(number)
}

/// The number each of `machines`, by name, their tool tables as the tool
/// library has them now, holds library tool `tool`, called `name`, under: the
/// tool itself, or one of its name and shape, as copies of a cutter are.
pub fn loaded_on<'a>(
    machines: &'a [(String, Machine)],
    name: &str,
    tool: &ToolSpec,
) -> Vec<(&'a str, u32)> {
    machines
        .iter()
        .filter_map(|(machine, m)| Some((machine.as_str(), m.loaded_as(name, tool)?)))
        .collect()
}

/// Where the tool library `tools` has the tool `held` is of, by its id: its
/// folder, its name and itself. None where it no longer has it.
fn in_library<'a>(
    held: &TableTool,
    tools: &'a Folder,
) -> Option<(Vec<String>, &'a str, &'a ToolSpec)> {
    tools.find_id(held.id.as_deref()?)
}

/// What the tool library `tools` calls the tool `held` is of now, or what it
/// was called where that no longer has it.
fn called(held: &TableTool, tools: Option<&Folder>) -> String {
    tools
        .and_then(|t| in_library(held, t))
        .map_or_else(|| held.name.clone(), |(_, name, _)| name.to_string())
}

/// What the Tools tab came to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Edited {
    /// The tool asked for, where one was.
    pub wanted: Option<ToolWanted>,
    /// What was done that the table alone does not show, to say.
    pub said: Option<String>,
}

/// The Tools tab of `machine`: its tool table, its tools named as the tool
/// library `tools` names them now, none where that could not be read. A
/// machine that is not `editable` shows its table and nothing to change it.
pub fn show(
    ui: &mut egui::Ui,
    machine: &mut Machine,
    tools: Option<&Folder>,
    m: Measure,
    editable: bool,
) -> Edited {
    let mut out = Edited::default();
    let table = &mut machine.tool_table;
    if table.is_empty() {
        hint(
            ui,
            "The tool table says which tool is loaded in this machine under each T number, and \
             jobs cut on it use those numbers. You can leave it empty, and each job then \
             numbers its own tools.",
        );
    } else {
        hint(
            ui,
            "These are the tools loaded in this machine. Jobs cut on it use these T numbers. \
             If you type a number another tool has, the two tools swap numbers.",
        );
    }
    if camcraft_session::uses_tool_numbers(&machine.post, None) == Some(false) {
        ui.add_space(theme::SPACE_2);
        hint(
            ui,
            "This machine's controller does not use tool numbers, so the tool table is \
             optional.",
        );
    }
    if !editable {
        ui.add_space(theme::SPACE_2);
        hint(
            ui,
            "You can't change a System machine's tool table. Copy the machine to your \
             machines, then add your tools to the copy.",
        );
    }
    ui.add_space(theme::SPACE_4);
    if !table.is_empty() {
        rows(ui, table, tools, m, editable, &mut out);
        ui.add_space(theme::SPACE_4);
    }
    if editable
        && widgets::button(
            ui,
            Variant::Secondary,
            Size::Md,
            Some(Icon::Plus),
            "Add tool…",
        )
        .on_hover_text("choose a tool from the tool library")
        .clicked()
    {
        out.wanted = Some(None);
    }
    out
}

/// How the table is looked through: kept by the page while the app runs.
#[derive(Debug, Clone)]
struct Look {
    filters: Filters,
    order: Order,
}

/// How many tools are enough to want a search over them.
const MANY: usize = 8;

/// The tools of `table`, one a row, ordered by the column chosen, by number to
/// begin with; where there are many, those searched for.
fn rows(
    ui: &mut egui::Ui,
    table: &mut Table,
    tools: Option<&Folder>,
    m: Measure,
    editable: bool,
    out: &mut Edited,
) {
    let mut moved = None;
    let mut taken = None;
    let gap = theme::SPACE_4;
    // Room for the buttons at the end of each row, and the gaps between its
    // columns; the name has what is left.
    let [number, kind, size] = [84.0, 80.0, 60.0];
    let actions = if editable { 112.0 } else { 0.0 };
    let left = ui.available_width() - number - kind - size - actions - 4.0 * gap;
    let name = left.clamp(MIN_NAME, MOST_NAME);
    let height = std::cell::Cell::new(theme::CONTROL_MD);
    let cell = |ui: &mut egui::Ui, width: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
        ui.allocate_ui_with_layout(
            egui::vec2(width, height.get()),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_width(width);
                add(ui);
            },
        );
    };
    // Each row's widgets are named for its tool, not for its place, so that a
    // press or the keyboard stays with the tool as numbers change the order.
    let page = ui.id().with("tool table");
    let mut seen: HashMap<egui::Id, usize> = HashMap::new();
    let mut look = ui
        .data(|d| d.get_temp::<Look>(page))
        .unwrap_or_else(|| Look {
            filters: Filters::default(),
            order: Order::by(Column::Number),
        });
    // What each tool is: as the library has it now, or, gone from there, as
    // much as the table says of it.
    let shapes: BTreeMap<u32, ToolSpec> = table
        .iter()
        .map(|(n, held)| {
            let tool = ToolSpec {
                kind: held.shape.kind,
                diameter: held.shape.diameter,
                ..ToolSpec::default()
            };
            (*n, tool)
        })
        .collect();
    let mut listed: Vec<Listed<'_>> = table
        .iter()
        .filter_map(|(n, held)| {
            let there = tools.and_then(|t| in_library(held, t));
            let (folder, name, tool) = match there {
                Some(there) => there,
                None => (Vec::new(), held.name.as_str(), shapes.get(n)?),
            };
            Some(Listed {
                folder,
                name,
                tool,
                number: Some(*n),
            })
        })
        .collect();
    let all = listed.len();
    if all >= MANY || !look.filters.is_empty() {
        let width = ui.available_width().min(360.0);
        look.filters.search(ui, page.with("search"), width);
        ui.add_space(theme::SPACE_2);
        look.filters.choices(ui, "machine-table", &listed);
        listed.retain(|t| look.filters.wants(t));
        ui.horizontal(|ui| look.filters.tally(ui, listed.len(), all));
        ui.add_space(theme::SPACE_2);
    }
    look.order.sort(&mut listed);
    egui::Grid::new("machine-tool-table")
        .num_columns(5)
        .spacing([gap, theme::ROW_GAP])
        .show(ui, |ui| {
            for (width, title, unit, by) in [
                (number, "Number", None, Column::Number),
                (name, "Tool", None, Column::Name),
                (kind, "Type", None, Column::Type),
                (size, "Ø", Some(m.unit()), Column::Size),
            ] {
                cell(ui, width, &mut |ui| {
                    column_header(ui, title, unit, by, &mut look.order, false);
                });
            }
            ui.end_row();
            for t in &listed {
                height.set(ROW);
                let Some((n, held)) = t.number.as_ref().and_then(|n| table.get_key_value(n)) else {
                    continue;
                };
                let there = tools.and_then(|t| in_library(held, t));
                let same = page.with((held.id.as_deref(), held.name.as_str()));
                // Two of one name with no id, as a file written by hand may
                // have, are told apart by which comes first.
                let nth = seen.entry(same).or_default();
                let row = same.with(*nth);
                *nth += 1;
                // Where the library has it, on hover: a copy of the cutter in
                // another folder is the same tool here.
                let at = there.as_ref().map(|(at, _, _)| folder_label(at));
                let missing = tools.is_some() && there.is_none();
                let (called, tool) = (t.name, t.tool);
                cell(ui, number, &mut |ui| {
                    if !editable {
                        ui.label(widgets::mono(format!("T{n}"), theme::TEXT_BASE));
                        return;
                    }
                    let mut to = *n;
                    let field = field::number(&mut to)
                        .of(Quantity::Count)
                        .within(TOOL_NUMBER)
                        .prefix("T")
                        .setting(format!("tool_table.{n}"))
                        .id(row.with("number"))
                        .typed_only();
                    if field::narrow(ui, |ui| ui.add(field))
                        .help(&topics::TOOL_NUMBER)
                        .changed()
                    {
                        moved = Some((*n, to));
                    }
                });
                cell(ui, name, &mut |ui| {
                    let cell = ui.scope(|ui| tool_cell(ui, called, tool, false, false));
                    cell.response.on_hover_text(match &at {
                        Some(at) => format!("{called}, in {at}"),
                        None => called.to_string(),
                    });
                });
                cell(ui, kind, &mut |ui| {
                    ui.label(widgets::hint_text(kind_name(tool.kind)));
                });
                cell(ui, size, &mut |ui| {
                    ui.label(widgets::mono(m.number(tool.diameter, 2), theme::TEXT_SM));
                });
                if editable {
                    cell(ui, actions, &mut |ui| {
                        let named = egui::UiBuilder::new().id(row.with("buttons"));
                        ui.scope_builder(named, |ui| {
                            if widgets::button(ui, Variant::Ghost, Size::Sm, None, "Change…")
                                .on_hover_text(format!("choose another tool for T{n}"))
                                .clicked()
                            {
                                out.wanted = Some(Some(*n));
                            }
                            if widgets::icon_button(
                                ui,
                                Icon::X,
                                "Remove from this machine's tool table",
                            )
                            .clicked()
                            {
                                taken = Some(*n);
                            }
                        });
                    });
                }
                ui.end_row();
                if missing {
                    height.set(theme::CONTROL_SM);
                    ui.label("");
                    cell(ui, name, &mut |ui| {
                        let said = egui::RichText::new("Not in the tool library")
                            .size(theme::TEXT_SM)
                            .color(widgets::Level::Warn.color());
                        ui.add(egui::Label::new(said).truncate()).on_hover_text(
                            "This tool is no longer in the tool library. It stays in the table, \
                             because the cutter may still be in the machine.",
                        );
                    });
                    ui.end_row();
                }
            }
        });
    ui.data_mut(|d| d.insert_temp(page, look));
    // The buttons' own row, by the number it was drawn under: before any
    // tool moves.
    if let Some(n) = taken {
        table.remove(&n);
    }
    if let Some((from, to)) = moved {
        // The tool to change goes on being the one pressed on.
        if let Some(Some(n)) = &mut out.wanted {
            if *n == from {
                *n = to;
            } else if *n == to {
                *n = from;
            }
        }
        if from != to
            && let (Some(tool), Some(other)) = (table.get(&from), table.get(&to))
        {
            let (name, other) = (called(tool, tools), called(other, tools));
            out.said = Some(format!(
                "'{name}' is now T{to}, and '{other}', which was T{to}, is now T{from}"
            ));
        }
        renumber(table, from, to);
    }
}

/// The least and the most a tool's name is given.
const MIN_NAME: f32 = 72.0;
const MOST_NAME: f32 = 320.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// A tool is called what the tool library calls it now, and, once it is
    /// deleted there or the library cannot be read, what it was called.
    #[test]
    fn a_tool_gone_from_the_library_keeps_its_name() {
        let tool = ToolSpec {
            id: Some("a".into()),
            ..ToolSpec::default()
        };
        let held = TableTool::of("1/4 upcut", &tool);
        let mut library = Folder::default();
        assert_eq!(called(&held, Some(&library)), "1/4 upcut");
        assert_eq!(called(&held, None), "1/4 upcut");
        library.tools.insert("quarter upcut".into(), tool);
        assert_eq!(called(&held, Some(&library)), "quarter upcut");
    }
}
