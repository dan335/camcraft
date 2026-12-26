//! The dialog that replaces a tool of a job with another ([decision 0132]):
//! what differs between the two, the operations that use the old one, each
//! ticked where it is to use the new, with what becomes of its speeds and
//! feeds, and the number the new one is called by. What it shows is worked out
//! by what then does it ([`Document::replacing`]).
//!
//! [decision 0132]: ../../../../docs/decisions/0132-tool-numbers-are-the-machines.md

use std::collections::BTreeMap;

use camcraft_core::job::quantity::Quantity;
use camcraft_core::job::{NumberFrom, ToolSpec, entries};
use camcraft_session::library::FolderPath;
use eframe::egui;

use crate::document::{
    At, Document, NewNumber, NewTool, Replaced, Replacing, Speeds, cut_settings,
};
use crate::tools::drawing::kind_name;
use crate::ui::field::choice;
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::widgets::{self, Level, Size, Variant, hint};
use crate::worker::DocId;

/// What the dialog has come to.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Nothing yet: it is still open.
    Open,
    /// Closed with nothing replaced.
    Cancelled,
    /// Replace it in these operations.
    Replace(Vec<At>),
}

/// The dialog, while it is open.
#[derive(Debug, Clone)]
pub struct ReplaceTool {
    /// The job.
    pub doc: DocId,
    /// The tool to replace, by its name in the job.
    pub old: String,
    /// The tool to use instead.
    pub new: NewTool,
    /// The folder of the tool library it is in, where it is from there.
    pub folder: FolderPath,
    /// The operations ticked or unticked by hand; the rest are ticked where
    /// the new tool can cut them.
    ticked: BTreeMap<At, bool>,
}

/// One thing that differs between two tools.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    /// What, as the tool library labels it.
    pub what: &'static str,
    /// What the old tool has.
    pub old: String,
    /// What the new one has.
    pub new: String,
}

/// What differs between `old` and `new`, of what a person chooses a tool by,
/// lengths in `m`.
pub fn differences(old: &ToolSpec, new: &ToolSpec, m: Measure) -> Vec<Difference> {
    let length = |v: Option<f64>| v.map_or_else(|| NOT_SET.into(), |v| m.length_trimmed(v));
    let nought = |v: f64| {
        if v == 0.0 {
            "none".into()
        } else {
            m.length_trimmed(v)
        }
    };
    let angle = |v: Option<f64>| v.map_or_else(|| NOT_SET.into(), |v| format!("{v}°"));
    let count = |v: Option<u32>| v.map_or_else(|| NOT_SET.into(), |v| v.to_string());
    let of = |t: &ToolSpec| -> [(&'static str, String); 9] {
        [
            ("Type", kind_name(t.kind).to_string()),
            ("Diameter", m.length_trimmed(t.diameter)),
            ("Corner radius", nought(t.corner)),
            ("Angle", angle(t.angle)),
            ("Tip diameter", nought(t.tip_diameter)),
            ("Pitch", length(t.pitch)),
            ("Flutes", count(t.flutes)),
            ("Cutting length", length(t.flute_length)),
            ("Stickout", length(t.stickout)),
        ]
    };
    of(old)
        .into_iter()
        .zip(of(new))
        .filter(|((_, a), (_, b))| a != b)
        .map(|((what, old), (_, new))| Difference { what, old, new })
        .collect()
}

/// What a value left out reads as.
const NOT_SET: &str = "not set";

/// How wide the dialog is.
const WIDTH: f32 = 560.0;

impl ReplaceTool {
    /// The dialog replacing tool `old` of job `doc` with `new`, which is in
    /// `folder` of the tool library where it is from there.
    pub fn new(doc: DocId, old: String, new: NewTool, folder: FolderPath) -> Self {
        Self {
            doc,
            old,
            new,
            folder,
            ticked: BTreeMap::new(),
        }
    }

    /// Whether operation `op` is ticked: as it was by hand, or where the new
    /// tool can cut it.
    fn is_ticked(&self, op: &Replaced) -> bool {
        !op.fixed && *self.ticked.get(&op.at).unwrap_or(&op.cannot.is_none())
    }

    /// The operations ticked, of those that use the old tool of `doc`.
    fn chosen(&self, doc: &Document) -> Vec<At> {
        let every = doc.replacing(&self.old, &self.new, &[]);
        every
            .iter()
            .flat_map(|r| &r.operations)
            .filter(|op| self.is_ticked(op))
            .map(|op| op.at.clone())
            .collect()
    }

    /// Draw it over `doc`, and say what it has come to.
    pub fn show(&mut self, ctx: &egui::Context, doc: &Document, m: Measure) -> Outcome {
        let chosen = self.chosen(doc);
        let (Some(plan), Some(old), Some(new)) = (
            doc.replacing(&self.old, &self.new, &chosen),
            doc.job.tools.get(&self.old),
            self.new.spec(&doc.job).cloned(),
        ) else {
            return Outcome::Cancelled;
        };
        let mut outcome = Outcome::Open;
        let title = format!("Replace {} with {}", self.old, self.new.name());
        let most = (ctx.content_rect().height() - 180.0).max(160.0);
        let modal = egui::Modal::new(egui::Id::new("replace-tool")).show(ctx, |ui| {
            ui.set_width(WIDTH.min(ctx.content_rect().width() - 64.0));
            widgets::dialog(
                ui,
                &title,
                |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(most)
                        .show(ui, |ui| {
                            // Clear of the scroll bar.
                            ui.set_width(ui.available_width() - theme::SPACE_4);
                            difference_rows(ui, old, &new, m);
                            ui.add_space(theme::SPACE_5);
                            self.operations(ui, &plan, m);
                            ui.add_space(theme::SPACE_5);
                            self.numbers(ui, &plan.numbers);
                        });
                },
                |ui| {
                    let replace = ui
                        .add_enabled_ui(!chosen.is_empty(), |ui| {
                            widgets::button(ui, Variant::Primary, Size::Md, None, "Replace")
                                .on_disabled_hover_text("Tick an operation first.")
                        })
                        .inner;
                    if replace.clicked() {
                        outcome = Outcome::Replace(chosen.clone());
                    }
                    if widgets::button(ui, Variant::Ghost, Size::Md, None, "Cancel").clicked() {
                        outcome = Outcome::Cancelled;
                    }
                },
            );
        });
        if outcome == Outcome::Open && modal.should_close() {
            outcome = Outcome::Cancelled;
        }
        outcome
    }

    /// The operations that use the old tool, each to tick.
    fn operations(&mut self, ui: &mut egui::Ui, plan: &Replacing, m: Measure) {
        widgets::section(ui, "Operations");
        hint(
            ui,
            &format!(
                "These operations use {}. Untick one to leave it as it is.",
                self.old
            ),
        );
        // Their setups are named where they are in more than one.
        let first = plan.operations.first().map(|op| &op.at.0);
        let several = plan.operations.iter().any(|op| Some(&op.at.0) != first);
        for op in &plan.operations {
            ui.add_space(theme::SPACE_3);
            let mut on = self.is_ticked(op);
            let name = if several {
                format!("{} in {}", op.name, op.at.0)
            } else {
                op.name.clone()
            };
            ui.add_enabled_ui(!op.fixed, |ui| {
                if choice::toggle(ui, &mut on, name).changed() {
                    self.ticked.insert(op.at.clone(), on);
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(theme::SPACE_6);
                ui.vertical(|ui| self.what_becomes(ui, op, m));
            });
        }
    }

    /// What becomes of operation `op`: whether the new tool can cut it, and
    /// its speeds and feeds.
    fn what_becomes(&self, ui: &mut egui::Ui, op: &Replaced, m: Measure) {
        if let Some(why) = &op.cannot {
            let said = format!("{} can't cut this operation: {why}.", self.new.name());
            widgets::error(ui, &said);
            if op.fixed {
                hint(
                    ui,
                    "camcraft chooses the tool that bores pin holes, so this one stays.",
                );
                return;
            }
        }
        match &op.speeds {
            Speeds::Preset(name) => hint(
                ui,
                &format!("Speeds and feeds come from the new tool's preset '{name}'."),
            ),
            Speeds::Kept => hint(
                ui,
                "Speeds and feeds stay as they are. The new tool has no preset for this stock.",
            ),
        };
        if !op.kept.is_empty() {
            let kept: Vec<String> = op.kept.iter().map(|path| said(op, path, m)).collect();
            hint(
                ui,
                &format!("You set these, so they stay: {}.", kept.join(", ")),
            );
        }
    }

    /// The numbers the new tool is called by.
    fn numbers(&self, ui: &mut egui::Ui, numbers: &[NewNumber]) {
        if numbers.is_empty() {
            return;
        }
        widgets::section(ui, "Tool number");
        for n in numbers {
            let (new, number, machine) = (self.new.name(), n.number.number, &n.machine);
            let text = match n.number.from {
                NumberFrom::Table => {
                    format!("{new} is T{number} on {machine}, where the machine has it loaded.")
                }
                NumberFrom::Typed if n.taken => format!(
                    "{new} takes T{number} on {machine} from {}, for this job only.",
                    self.old
                ),
                _ => format!("{new} is T{number} on {machine}, a number of its own."),
            };
            hint(ui, &text);
            if let Some(to) = n.old_moves_to {
                hint(ui, &format!("{} is then T{to} there.", self.old));
            }
            if let Some(other) = &n.clash {
                let said = format!(
                    "'{other}' is also T{number} on {machine}. Give one of them another number \
                     in the NC program, under Tools."
                );
                widgets::diagnostic(ui, Level::Err, &said, |_| {});
            }
        }
    }
}

/// What differs between tools `old` and `new`, and whether the toolpaths
/// change for it.
fn difference_rows(ui: &mut egui::Ui, old: &ToolSpec, new: &ToolSpec, m: Measure) {
    let differs = differences(old, new, m);
    widgets::section(ui, "What is different");
    if differs.is_empty() {
        hint(ui, "The two tools have the same type and size.");
        return;
    }
    egui::Grid::new("replace-differences")
        .num_columns(4)
        .spacing([theme::SPACE_4, theme::SPACE_2])
        .show(ui, |ui| {
            for d in &differs {
                ui.label(widgets::hint_text(d.what));
                ui.label(widgets::mono(&d.old, theme::TEXT_SM));
                ui.label(widgets::hint_text("→"));
                ui.label(widgets::mono(&d.new, theme::TEXT_SM));
                ui.end_row();
            }
        });
    ui.add_space(theme::SPACE_2);
    if old.shape().is_as(&new.shape()) {
        hint(ui, "The cutter has the same type and size.");
    } else {
        ui.label(
            egui::RichText::new("The toolpaths will change, because the cutter is different.")
                .color(Level::Warn.color()),
        );
    }
}

/// The setting at `path` of `op` as it is kept: its label and its value, or
/// its formula.
fn said(op: &Replaced, path: &str, m: Measure) -> String {
    let entry = entries::of(path, op.operation.strategy.name());
    let label = match path {
        "passes.stock_to_leave.radial" => "stock to leave on the wall".to_string(),
        "passes.stock_to_leave.axial" => "stock to leave on the floor".to_string(),
        _ => entry
            .and_then(|e| e.shown().next())
            .map_or_else(|| path.to_string(), |s| s.label.to_lowercase()),
    };
    if let Some(formula) = op.operation.expressions.get(path) {
        return format!("{label} = {formula}");
    }
    let settings = cut_settings(&op.operation);
    let value = settings.iter().find(|(p, _)| *p == path);
    let Some(value) = value.and_then(|(_, v)| *v) else {
        return label;
    };
    let shown = match entry.and_then(entries::Entry::quantity) {
        Some(Quantity::Length) => m.length_trimmed(value),
        Some(Quantity::Feed) => format!("{} {}", m.feed_number(value), m.feed_unit()),
        Some(Quantity::Angle) => format!("{value}°"),
        Some(Quantity::Speed) => format!("{value} rev/min"),
        _ => value.to_string(),
    };
    format!("{label} {shown}")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use camcraft_core::job::ToolKind;

    /// Only what differs is listed, each with what both tools have.
    #[test]
    fn only_what_differs_is_listed() {
        let old = ToolSpec {
            diameter: 6.0,
            flutes: Some(2),
            ..ToolSpec::default()
        };
        assert!(differences(&old, &old, Measure::Metric).is_empty());
        let new = ToolSpec {
            kind: ToolKind::Bullnose,
            corner: 0.5,
            stickout: Some(30.0),
            ..old.clone()
        };
        let listed: Vec<(&str, String, String)> = differences(&old, &new, Measure::Metric)
            .into_iter()
            .map(|d| (d.what, d.old, d.new))
            .collect();
        let row = |what, a: &str, b: &str| (what, a.to_string(), b.to_string());
        assert_eq!(
            listed,
            [
                row("Type", "flat", "bullnose"),
                row("Corner radius", "none", "0.5 mm"),
                row("Stickout", "not set", "30 mm"),
            ]
        );
    }
}
