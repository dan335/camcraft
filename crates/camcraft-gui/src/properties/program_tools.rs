//! The Tools list of an NC program's panel: each tool it writes, with the
//! number it is called by, the operations that use it, and whether the machine
//! has it loaded under that number ([decision 0132]). A number can be typed
//! for this job, and taken back. Nothing here changes the machine.
//!
//! The panel is too narrow for four columns, so each tool is a block: its
//! number and name on one line, and the rest under them.
//!
//! [decision 0132]: ../../../../docs/decisions/0132-tool-numbers-are-the-machines.md

use camcraft_core::job::limits::output as limits;
use camcraft_core::job::quantity::Quantity;
use camcraft_core::job::{NotAsLoaded, NumberFrom};
use camcraft_session::library::follow::Libraries;
use eframe::egui;

use crate::document::{Loaded, ProgramTool};
use crate::help::Help as _;
use crate::help::topics::output as topics;
use crate::ui::field;
use crate::ui::theme;
use crate::ui::widgets::{self, Level, Size, Variant, hint};

/// What Replace does, on its hover: in an NC program's Tools list and on an
/// operation's Tool tab.
pub(super) const REPLACE_SAID: &str =
    "Use another tool instead, in every operation of this job that uses this one.";

/// What was done in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Done {
    /// This number was typed for the tool, or, for none, the one typed was
    /// taken back.
    Number(String, Option<u32>),
    /// Another tool is wanted instead of this one: the tool library's of
    /// this id, or, for none, one to be chosen.
    Replace(String, Option<String>),
}

/// The card listing `tools`, those an NC program writes for `machine`: what
/// was done in it, in order. The tool library, of `libraries`, is where the
/// tool a machine now has instead is offered from.
pub(super) fn show(
    ui: &mut egui::Ui,
    machine: &str,
    tools: &[ProgramTool],
    libraries: &Libraries<'_>,
) -> Vec<Done> {
    let mut done = Vec::new();
    widgets::topic_card(
        ui,
        &topics::TOOLS_CARD,
        |_| {},
        |ui| {
            if tools.is_empty() {
                hint(ui, "This NC program has no tools yet.");
            }
            for (i, tool) in tools.iter().enumerate() {
                if i > 0 {
                    ui.add_space(theme::SPACE_3);
                    ui.separator();
                    ui.add_space(theme::SPACE_3);
                }
                // Its widgets its own, whichever machine and place it has.
                ui.push_id((machine, &tool.tool), |ui| {
                    row(ui, machine, tool, libraries, &mut done);
                });
            }
        },
    );
    done
}

/// One tool of the list.
fn row(
    ui: &mut egui::Ui,
    machine: &str,
    tool: &ProgramTool,
    libraries: &Libraries<'_>,
    done: &mut Vec<Done>,
) {
    let typed = tool.number.from == NumberFrom::Typed;
    ui.horizontal(|ui| {
        let mut n = tool.number.number;
        let field = field::number(&mut n)
            .of(Quantity::Count)
            .within(limits::TOOL_NUMBER)
            .prefix("T")
            .setting(format!("tool_numbers.{}", tool.tool))
            // One passed on the way may be another tool's, which would then
            // be given another number.
            .typed_only();
        if field::narrow(ui, |ui| ui.add(field))
            .help(&topics::TOOL_NUMBER)
            .changed()
        {
            done.push(Done::Number(tool.tool.clone(), Some(n)));
        }
        if typed
            && widgets::reset_button(ui)
                .on_hover_text("Use the machine's number again")
                .clicked()
        {
            done.push(Done::Number(tool.tool.clone(), None));
        }
        // The button first, from the right, so a long name is cut before it.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::button(ui, Variant::Ghost, Size::Sm, None, "Replace…")
                .on_hover_text(REPLACE_SAID)
                .clicked()
            {
                done.push(Done::Replace(tool.tool.clone(), None));
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(&tool.tool).strong()).truncate())
                    .on_hover_text(&tool.tool);
            });
        });
    });
    hint(ui, &used_by(tool));
    if typed {
        let said = format!("T{} is set for this job only.", tool.number.number);
        ui.add(
            egui::Label::new(egui::RichText::new(said).color(theme::egui_color(theme::accent())))
                .wrap(),
        );
    }
    on_the_machine(ui, machine, tool);
    // The machine now has another cutter there: that one is offered, never
    // put in by itself.
    if let (Loaded::Not(NotAsLoaded::AnotherCutter(held)), Some(id)) = (&tool.loaded, &tool.held_id)
        && libraries.tool(id).is_some()
        && widgets::button(ui, Variant::Secondary, Size::Sm, None, "Replace with it…")
            .on_hover_text(format!("Replace {} with {held} in this job.", tool.tool))
            .clicked()
    {
        done.push(Done::Replace(tool.tool.clone(), Some(id.clone())));
    }
    if let Some(other) = &tool.clash {
        let said = format!(
            "'{}' and '{other}' are both T{} on {machine}. Give one of them another number.",
            tool.tool, tool.number.number
        );
        widgets::diagnostic(ui, Level::Err, &said, |_| {});
    }
}

/// Which operations use `tool`: named, and with their setups where they are
/// of more than one.
fn used_by(tool: &ProgramTool) -> String {
    let several = tool.used_by.len() > 1;
    let setups: Vec<String> = tool
        .used_by
        .iter()
        .map(|(setup, ops)| {
            let ops = ops.join(", ");
            if several {
                format!("{ops} in {setup}")
            } else {
                ops
            }
        })
        .collect();
    format!("Used by {}.", setups.join("; "))
}

/// How the machine's tool table has `tool`: nothing where the table is empty
/// or the controller uses no numbers.
fn on_the_machine(ui: &mut egui::Ui, machine: &str, tool: &ProgramTool) {
    let n = tool.number.number;
    let (level, said) = match &tool.loaded {
        Loaded::Unsaid => return,
        Loaded::AsUsed => (Level::Ok, format!("Loaded as T{n} on {machine}.")),
        Loaded::Not(NotAsLoaded::LoadedAs(there)) => (
            Level::Warn,
            format!("Loaded as T{there} on {machine}, not T{n}."),
        ),
        Loaded::Not(NotAsLoaded::AnotherCutter(held)) => {
            (Level::Warn, format!("T{n} is now the {held} on {machine}."))
        }
        Loaded::Not(NotAsLoaded::NotInTable) => {
            (Level::Warn, format!("Not in the tool table of {machine}."))
        }
    };
    ui.horizontal(|ui| {
        widgets::status_dot(ui, level.color(), true);
        ui.add(egui::Label::new(widgets::hint_text(said)).wrap());
    });
}
