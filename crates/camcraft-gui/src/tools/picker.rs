//! Choosing a tool: an operation's, from the tools the job already has or
//! from a folder of the library, or one loaded in a machine, from the library.
//!
//! A library tool is put into the job when chosen, and the job's copy follows
//! the library's tool from then on; a copy of it the job already holds is used
//! again rather than put in twice. One of the tool's presets is chosen with it,
//! the one for the stock's material to begin with, or one worked out for its
//! metal ([`camcraft_session::library::presets`]), and its values are copied into the
//! operation, where they stay the operation's.

use camcraft_job::{Job, Machine, Material, ToolSpec};
use camcraft_session::library::presets::{self, ForMachine};
use camcraft_session::library::{Folder, FolderPath, folder_label, tool_matches};
use eframe::egui;

use crate::document::made_in;
use crate::tools::drawing::{kind_name, paint_tool};
use crate::tools::table::{column_header, dim, name_cell, number, selected_edge, tool_table};
use crate::worker::DocId;
use camcraft_ui::field::choice;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Size, Variant, hint_text};

/// Where the table's tools come from.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Source {
    /// The job's own tools.
    Job,
    /// A folder of the library, and the folders inside it.
    Library(FolderPath),
}

/// What was chosen.
#[derive(Debug, Clone, PartialEq)]
pub enum Picked {
    /// One of the job's own tools, by name.
    Job(String),
    /// A library tool: its folder and name there, and what it is.
    Library(FolderPath, String, Box<ToolSpec>),
}

/// What the picker has come to.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Nothing yet: it is still open.
    Open,
    /// Closed without choosing.
    Cancelled,
    /// A tool, and which of its presets to copy into the operation, if any.
    Chosen {
        /// The tool.
        tool: Picked,
        /// Its preset, by name.
        preset: Option<String>,
    },
}

/// What a tool is chosen for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum For {
    /// An operation: its job, its setup and its place there.
    Operation(DocId, String, usize),
    /// Another tool of the job, by name, that is to be replaced with it in
    /// the operations that use it; the tools shown under their numbers on
    /// this machine of the job's.
    Replace(DocId, String, Option<String>),
    /// The tool table of one of the person's machines, by name: under this
    /// number in place of the tool there, or, for none, under the next.
    Machine(String, Option<u32>),
}

/// What the picker is drawn over.
pub struct Over<'a> {
    /// The job a tool is chosen in: its own tools are offered too. None for a
    /// machine's table, which is of no job.
    pub job: Option<&'a Job>,
    /// The machine whose numbers the tools are shown under.
    pub numbers: Numbers<'a>,
}

/// The machine whose numbers the picker shows tools under.
pub enum Numbers<'a> {
    /// The job's machine of this name, or none.
    Job(Option<String>),
    /// A machine of the machine library, or none.
    Machine(Option<&'a Machine>),
}

impl<'a> Over<'a> {
    /// The machine itself, whose tool table numbers the library's tools.
    fn machine(&self) -> Option<&'a Machine> {
        match &self.numbers {
            Numbers::Job(name) => self.job?.machine(name.as_deref()),
            Numbers::Machine(m) => *m,
        }
    }

    /// Its name in the job.
    fn in_job(&self) -> Option<&str> {
        match &self.numbers {
            Numbers::Job(name) => name.as_deref(),
            Numbers::Machine(_) => None,
        }
    }
}

/// The picker, while it is open.
#[derive(Debug, Clone)]
pub struct ToolPicker {
    /// What it is choosing for.
    pub target: For,
    source: Source,
    filter: String,
    /// The row chosen: its folder (for the library) and name.
    chosen: Option<(Source, FolderPath, String)>,
    /// The chosen tool's preset to apply, by name; none keeps the operation's values.
    preset: Option<String>,
}

/// A row of the table: the tool's folder below the source, its name, itself,
/// and its number on the machine where it has one there.
type Row<'a> = (FolderPath, &'a str, &'a ToolSpec, Option<u32>);

impl ToolPicker {
    /// A picker for operation `op` of `setup` in job `doc`, opening on the job's
    /// tools, with the operation's own chosen, when it has any.
    pub fn new(doc: DocId, setup: String, op: usize, job: &Job) -> Self {
        let operation = job
            .setups
            .iter()
            .find(|s| s.name == setup)
            .and_then(|s| s.operations.get(op));
        let current = operation
            .and_then(|o| o.tool.clone())
            .filter(|t| job.tools.contains_key(t));
        let preset = operation.and_then(|o| o.preset.clone());
        Self {
            target: For::Operation(doc, setup, op),
            source: if job.tools.is_empty() {
                Source::Library(Vec::new())
            } else {
                Source::Job
            },
            filter: String::new(),
            chosen: current.map(|t| (Source::Job, Vec::new(), t)),
            preset,
        }
    }

    /// A picker for the tool table of machine `machine`, one of the person's,
    /// under number `under` or the next, opening on the library.
    pub fn for_machine(machine: String, under: Option<u32>) -> Self {
        Self {
            target: For::Machine(machine, under),
            source: Source::Library(Vec::new()),
            filter: String::new(),
            chosen: None,
            preset: None,
        }
    }

    /// A picker for the tool to use instead of tool `old` of `job`, `doc`, the
    /// tools under their numbers on its machine `machine`: opening on the
    /// job's tools where it has others.
    pub fn to_replace(doc: DocId, old: String, machine: Option<String>, job: &Job) -> Self {
        Self {
            target: For::Replace(doc, old, machine),
            source: if job.tools.len() > 1 {
                Source::Job
            } else {
                Source::Library(Vec::new())
            },
            filter: String::new(),
            chosen: None,
            preset: None,
        }
    }

    /// Whether what is chosen, `picked`, is the tool of `job` to be replaced.
    fn is_the_old(&self, job: Option<&Job>, picked: &Picked) -> bool {
        match (&self.target, job) {
            (For::Replace(_, old, _), Some(job)) => match picked {
                Picked::Job(name) => name == old,
                Picked::Library(_, _, spec) => {
                    spec.id.is_some() && job.tools.get(old).is_some_and(|t| t.id == spec.id)
                }
            },
            _ => false,
        }
    }

    /// Its title, and what its answer is called.
    fn words(&self) -> (String, &'static str) {
        match &self.target {
            For::Operation(..) => ("Select tool".into(), "Use this tool"),
            For::Replace(_, old, _) => (format!("Replace {old} with"), "Continue…"),
            For::Machine(machine, None) => (format!("Add a tool to {machine}"), "Add this tool"),
            For::Machine(machine, Some(n)) => (
                format!("Choose the tool for T{n} on {machine}"),
                "Use this tool",
            ),
        }
    }

    /// Draw it over `over`, and say what it has come to.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        over: &Over<'_>,
        library: &Folder,
        m: Measure,
    ) -> Outcome {
        let mut outcome = Outcome::Open;
        let (title, answer) = self.words();
        let for_operation = matches!(self.target, For::Operation(..));
        let modal = egui::Modal::new(egui::Id::new("tool-picker")).show(ctx, |ui| {
            // A fixed size throughout. The tool's picture fills the width it is
            // given and a divider the height, and a window sizes itself to what it
            // holds, so anything left free would grow the window every frame.
            ui.set_width(860.0);
            // Drawn in the body, answered in the footer.
            let picked = std::cell::RefCell::new(None);
            widgets::dialog(
                ui,
                &title,
                |ui| {
                    let body = egui::vec2(860.0, 420.0);
                    let row = egui::Layout::left_to_right(egui::Align::Min);
                    ui.allocate_ui_with_layout(body, row, |ui| {
                        ui.set_min_size(body);
                        ui.vertical(|ui| {
                            ui.set_width(200.0);
                            egui::ScrollArea::vertical()
                                .id_salt("picker-sources")
                                .max_height(body.y)
                                .show(ui, |ui| self.sources(ui, over.job, library));
                        });
                        ui.separator();
                        ui.vertical(|ui| {
                            ui.set_width(380.0);
                            ui.add(
                                camcraft_ui::field::filter(&mut self.filter)
                                    .hint("filter")
                                    .width(ui.available_width()),
                            );
                            self.table(ui, over, library, m, body.y - 30.0);
                        });
                        ui.separator();
                        ui.vertical(|ui| {
                            ui.set_width(240.0);
                            if let Some(tool) = self.chosen_tool(over.job, library) {
                                paint_tool(ui, tool, None, m);
                                ui.label(&tool.comment);
                                if let (For::Operation(_, setup, _), Some(job)) =
                                    (self.target.clone(), over.job)
                                {
                                    ui.add_space(6.0);
                                    self.preset_choice(ui, tool, made_in(job, &setup));
                                }
                            } else {
                                ui.label(hint_text("Choose a tool to see it."));
                            }
                        });
                    });
                    let found = self.picked(over.job, library);
                    let old = found
                        .as_ref()
                        .is_some_and(|p| self.is_the_old(over.job, p));
                    picked.replace(Some((
                        (found, old),
                        self.preset.clone(),
                        matches!(self.chosen, Some((Source::Library(_), _, _))),
                    )));
                },
                |ui| {
                    let ((picked, old), preset, from_library) =
                        picked.take().unwrap_or(((None, false), None, false));
                    let picked = picked.filter(|_| !old);
                    let r = ui
                        .add_enabled_ui(picked.is_some(), |ui| {
                            widgets::button(ui, Variant::Primary, Size::Md, None, answer)
                        })
                        .inner;
                    if r.clicked()
                        && let Some(tool) = picked
                    {
                        outcome = Outcome::Chosen { tool, preset };
                    }
                    if widgets::button(ui, Variant::Ghost, Size::Md, None, "Cancel").clicked() {
                        outcome = Outcome::Cancelled;
                    }
                    if old {
                        ui.label(hint_text("This is the tool you are replacing."));
                    } else if from_library && for_operation {
                        ui.label(hint_text(
                            "This tool is in the tool library. Change it in the Tools window, and the change applies to every job that uses it.",
                        ));
                    }
                },
            );
        });
        if outcome == Outcome::Open && modal.should_close() {
            outcome = Outcome::Cancelled;
        }
        outcome
    }

    fn sources(&mut self, ui: &mut egui::Ui, job: Option<&Job>, library: &Folder) {
        if let Some(job) = job {
            let text = format!("In this job ({})", job.tools.len());
            if widgets::lit_button(
                ui,
                self.source == Source::Job,
                &text,
                theme::TEXT_BASE,
                None,
            )
            .clicked()
            {
                self.source = Source::Job;
            }
            ui.add_space(6.0);
        }
        ui.label(hint_text("Library"));
        for path in library.folder_paths() {
            let count = library.at(&path).map_or(0, Folder::count);
            let name = path.last().map_or("Library", String::as_str);
            ui.horizontal(|ui| {
                // Whole points of indent per level: a few levels at most.
                #[allow(clippy::cast_precision_loss)]
                let indent = path.len() as f32 * 14.0;
                ui.add_space(indent);
                let here = self.source == Source::Library(path.clone());
                let label = format!("{name} ({count})");
                if widgets::lit_button(ui, here, &label, theme::TEXT_BASE, None).clicked() {
                    self.source = Source::Library(path.clone());
                }
            });
        }
    }

    /// The rows showing, by number, those with none last: folder (below the
    /// source), name, tool, and its number on the machine: the job's for a
    /// tool of the job, the machine's tool table's for the library's.
    fn rows<'a>(&self, over: &Over<'a>, library: &'a Folder) -> Vec<Row<'a>> {
        let mut rows: Vec<Row<'_>> = match &self.source {
            Source::Job => {
                let Some(job) = over.job else {
                    return Vec::new();
                };
                let numbers = job.tool_numbers_on(over.in_job());
                job.tools
                    .iter()
                    .filter(|(n, t)| tool_matches(n, t, &self.filter))
                    .map(|(n, t)| {
                        let number = numbers.get(n.as_str()).map(|n| n.number);
                        (Vec::new(), n.as_str(), t, number)
                    })
                    .collect()
            }
            Source::Library(path) => {
                let Some(here) = library.at(path) else {
                    return Vec::new();
                };
                let machine = over.machine();
                here.find(true, &self.filter)
                    .into_iter()
                    .map(|(sub, n, t)| (sub, n, t, machine.and_then(|m| m.loaded_as(n, t))))
                    .collect()
            }
        };
        // Compared in place: a key would copy a folder path per comparison, every
        // frame.
        rows.sort_by(|(fa, na, _, a), (fb, nb, _, b)| {
            (a.is_none(), a, fa, na).cmp(&(b.is_none(), b, fb, nb))
        });
        rows
    }

    /// The tools of the source showing, as the tool library lists them, in a
    /// table at most `height` tall. Clicking one chooses it.
    fn table(
        &mut self,
        ui: &mut egui::Ui,
        over: &Over<'_>,
        library: &Folder,
        m: Measure,
        height: f32,
    ) {
        let rows = self.rows(over, library);
        if rows.is_empty() {
            ui.label(hint_text(match self.source {
                Source::Job => "This job has no tools yet. Choose one from the library.",
                Source::Library(_) => "No tools here. Add them in the tool library.",
            }));
            return;
        }
        let mut clicked = None;
        let right = egui::Layout::right_to_left(egui::Align::Center);
        tool_table(ui, "picker-tools", egui::Sense::click())
            .max_scroll_height(height)
            .column(egui_extras::Column::exact(44.0))
            .column(
                egui_extras::Column::initial(132.0)
                    .at_least(72.0)
                    .clip(true),
            )
            .column(egui_extras::Column::initial(84.0).at_least(56.0).clip(true))
            .column(egui_extras::Column::exact(56.0))
            .column(egui_extras::Column::remainder().at_least(40.0).clip(true))
            .header(theme::CONTROL_MD, |mut header| {
                header.col(|ui| {
                    ui.add_space(theme::SPACE_3);
                    column_header(ui, "T", None, None, false);
                });
                header.col(|ui| {
                    column_header(ui, "Name", None, None, false);
                });
                header.col(|ui| {
                    column_header(ui, "Type", None, None, false);
                });
                header.col(|ui| {
                    column_header(ui, "Ø", Some(m.unit()), None, true);
                });
                header.col(|ui| {
                    column_header(ui, "In", None, None, false);
                });
            })
            .body(|mut body| {
                for (sub, name, tool, tool_number) in rows {
                    let is = self
                        .chosen
                        .as_ref()
                        .is_some_and(|(s, f, n)| *s == self.source && *f == sub && n == name);
                    body.row(theme::CONTROL_MD, |mut row| {
                        row.set_selected(is);
                        row.col(|ui| {
                            selected_edge(ui, is);
                            match tool_number {
                                Some(n) => ui.add(number(format!("T{n}"))),
                                None => ui.add(dim("–".into())),
                            };
                        });
                        row.col(|ui| name_cell(ui, name, is));
                        row.col(|ui| {
                            ui.add(dim(kind_name(tool.kind).to_string()).selectable(false));
                        });
                        row.col(|ui| {
                            ui.with_layout(right, |ui| ui.add(number(m.number(tool.diameter, 2))));
                        });
                        row.col(|ui| {
                            let folder = if sub.is_empty() {
                                String::new()
                            } else {
                                folder_label(&sub)
                            };
                            ui.add(dim(folder).selectable(false));
                        });
                        if row.response().clicked() {
                            clicked = Some((sub.clone(), name.to_string()));
                        }
                    });
                }
            });
        if let Some((sub, name)) = clicked {
            self.chosen = Some((self.source.clone(), sub, name));
            self.preset = match (&self.target, over.job) {
                (For::Operation(_, setup, _), Some(job)) => {
                    let (material, machine) = made_in(job, setup);
                    self.chosen_tool(over.job, library)
                        .and_then(|t| presets::choose(t, material, machine))
                        .map(|t| t.preset.name.clone())
                }
                _ => None,
            };
        }
    }

    /// Which of the tool's presets to copy into the operation: its own, and
    /// in a metal it has none for, the one worked out: for the material and
    /// the machine of the operation's setup.
    fn preset_choice(
        &mut self,
        ui: &mut egui::Ui,
        tool: &ToolSpec,
        (material, machine): (Option<Material>, ForMachine<'_>),
    ) {
        let offered = presets::offered(tool, material, machine);
        if self
            .preset
            .as_ref()
            .is_some_and(|name| !offered.iter().any(|p| p.name == *name))
        {
            self.preset = None;
        }
        if offered.is_empty() {
            ui.label(hint_text(
                "This tool has no presets. The operation keeps its speeds and feeds.",
            ));
            return;
        }
        ui.label("Preset");
        let none = "none, keep the operation's";
        let choices: Vec<Option<String>> = offered
            .iter()
            .map(|p| Some(p.name.clone()))
            .chain([None])
            .collect();
        ui.scope(|ui| {
            ui.spacing_mut().combo_width = 220.0;
            choice::select(ui, "picker-preset", &mut self.preset, &choices, |p| {
                p.as_deref().unwrap_or(none).to_string()
            });
        });
        let chosen = self
            .preset
            .as_ref()
            .and_then(|n| offered.iter().find(|p| p.name == *n));
        if let Some(p) = chosen {
            if !p.comment.is_empty() {
                ui.label(hint_text(&p.comment));
            }
            ui.label(hint_text("Its values are copied into the operation."));
        }
    }

    fn chosen_tool<'a>(&self, job: Option<&'a Job>, library: &'a Folder) -> Option<&'a ToolSpec> {
        let (source, sub, name) = self.chosen.as_ref()?;
        match source {
            Source::Job => job?.tools.get(name),
            Source::Library(path) => {
                let mut at = path.clone();
                at.extend(sub.iter().cloned());
                library.at(&at)?.tools.get(name)
            }
        }
    }

    fn picked(&self, job: Option<&Job>, library: &Folder) -> Option<Picked> {
        let (source, sub, name) = self.chosen.as_ref()?;
        let tool = self.chosen_tool(job, library)?;
        Some(match source {
            Source::Job => Picked::Job(name.clone()),
            Source::Library(path) => {
                let mut folder = path.clone();
                folder.extend(sub.iter().cloned());
                Picked::Library(folder, name.clone(), Box::new(tool.clone()))
            }
        })
    }
}
