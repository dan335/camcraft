//! Choosing a tool: an operation's, from those loaded in the machine it is cut
//! on, the tools the job already has or a folder of the library; or one to load
//! in a machine, from the library.
//!
//! It opens on the machine's tools where the machine has a tool table and the
//! operation can use one of them: those need no tool change by hand. A tool
//! there is the library's, found from the table by its id, so choosing it is
//! choosing it in the library.
//!
//! A library tool is put into the job when chosen, and the job's copy follows
//! the library's tool from then on; a copy of it the job already holds is used
//! again rather than put in twice. One of the tool's presets is chosen with it,
//! the one for the stock's material to begin with, or one worked out for its
//! metal ([`camcraft_session::library::presets`]), and its values are copied into the
//! operation, where they stay the operation's.

use camcraft_job::{Job, Machine, Material, Operation, TableTool, ToolSpec};
use camcraft_session::library::presets::{self, ForMachine};
use camcraft_session::library::system::SYSTEM;
use camcraft_session::library::{Folder, FolderPath};
use eframe::egui;

use crate::document::made_in;
use crate::tools::drawing::{kind_name, paint_tool};
use crate::tools::list::{self, Column, Filters, Key, Listed, Order, ROW, folder_cell, tool_cell};
use crate::tools::table::{column_header, dim, number, selected_edge, tool_table};
use crate::worker::DocId;
use camcraft_ui::field::choice;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Icon, Size, Variant, hint_text};

/// Where the table's tools come from.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Source {
    /// Those loaded in the machine, by its tool table.
    Machine,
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
            Numbers::Job(name) => self.job?.spec(name.as_deref()?),
            Numbers::Machine(m) => *m,
        }
    }

    /// Its name, where tools are chosen from those loaded in it: a job's
    /// machine with a tool table. One a tool is being loaded in offers none.
    fn loaded(&self) -> Option<(&str, &'a Machine)> {
        let machine = self.machine().filter(|m| !m.tool_table.is_empty())?;
        Some((self.in_job()?, machine))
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
    /// Where the tools listed are from: worked out as it is first drawn, when
    /// the machine and the library are there to tell.
    source: Option<Source>,
    filters: Filters,
    /// Tools the operation cannot cut with are left out.
    only_usable: bool,
    /// The tool chosen.
    chosen: Option<Chosen>,
    /// The chosen tool's preset to apply, by name; none keeps the operation's values.
    preset: Option<String>,
    /// Just opened: the table goes to the tool chosen.
    opening: bool,
    /// The keyboard goes to the search: as it opens, and after a click in its
    /// lists, so that the next words typed go there.
    to_search: bool,
}

/// The tool chosen in the picker, by where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Chosen {
    /// One of the job's, by name.
    Job(String),
    /// One of the library's: its folder there and its name.
    Library(FolderPath, String),
}

impl Chosen {
    /// Whether it is `row` of the tools from `source`. A tool of `job` is also
    /// the row of the machine's that is the library tool it follows.
    fn is(&self, row: &Listed<'_>, source: &Source, job: Option<&Job>) -> bool {
        match (self, source) {
            (Self::Job(name), Source::Job) => name == row.name,
            (Self::Job(name), Source::Machine) => job
                .and_then(|j| j.tools.get(name))
                .is_some_and(|t| t.id.is_some() && t.id == row.tool.id),
            (Self::Library(folder, name), Source::Machine | Source::Library(_)) => {
                *folder == row.folder && name == row.name
            }
            _ => false,
        }
    }
}

/// How the picker's tools are ordered, kept from one opening to the next
/// under this name.
fn kept_order() -> egui::Id {
    egui::Id::new("tool picker order")
}

/// The search field's name.
fn search_field() -> egui::Id {
    egui::Id::new("tool picker search")
}

/// The width of the folders, and of what is said of the tool chosen.
const FOLDERS: f32 = 210.0;
const ABOUT: f32 = 260.0;

impl ToolPicker {
    /// A picker for operation `op` of `setup` in job `doc`, with the
    /// operation's own tool chosen, when it has one.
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
            source: None,
            filters: Filters::default(),
            only_usable: true,
            chosen: current.map(Chosen::Job),
            preset,
            opening: true,
            to_search: true,
        }
    }

    /// A picker for the tool table of machine `machine`, one of the person's,
    /// under number `under` or the next.
    pub fn for_machine(machine: String, under: Option<u32>) -> Self {
        Self {
            target: For::Machine(machine, under),
            source: None,
            filters: Filters::default(),
            only_usable: true,
            chosen: None,
            preset: None,
            opening: true,
            to_search: true,
        }
    }

    /// A picker for the tool to use instead of tool `old` of job `doc`, the
    /// tools under their numbers on its machine `machine`.
    pub fn to_replace(doc: DocId, old: String, machine: Option<String>) -> Self {
        Self {
            target: For::Replace(doc, old, machine),
            source: None,
            filters: Filters::default(),
            only_usable: true,
            chosen: None,
            preset: None,
            opening: true,
            to_search: true,
        }
    }

    /// Where it opens: on the tool chosen, on the machine where that is loaded
    /// and else in the job; with none chosen, on the machine where the
    /// operation can use one of its tools, on the job where it has tools to
    /// choose, and else on the library.
    fn first_source(&self, over: &Over<'_>, library: &Folder) -> Source {
        let op = self.operation(over.job);
        let usable = |t: &ToolSpec| op.as_ref().is_none_or(|op| op.cannot_use(t).is_none());
        let on_machine = Self::on_machine(over, library).0;
        let least = usize::from(matches!(self.target, For::Replace(..)));
        match &self.chosen {
            Some(c)
                if on_machine
                    .iter()
                    .any(|t| c.is(t, &Source::Machine, over.job)) =>
            {
                Source::Machine
            }
            Some(Chosen::Job(_)) => Source::Job,
            _ if on_machine.iter().any(|t| usable(t.tool)) => Source::Machine,
            _ if over.job.is_some_and(|j| j.tools.len() > least) => Source::Job,
            _ => Source::Library(Vec::new()),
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

    /// The operation the tool is for, less its stepover: that is changed with
    /// the tool, by its preset or by hand, and rules none out.
    fn operation(&self, job: Option<&Job>) -> Option<Operation> {
        let For::Operation(_, setup, at) = &self.target else {
            return None;
        };
        let setup = job?.setups.iter().find(|s| s.name == *setup)?;
        let mut op = setup.operations.get(*at)?.clone();
        op.passes.stepover = 0.0;
        Some(op)
    }

    /// Draw it over `over`, and say what it has come to.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        over: &Over<'_>,
        library: &Folder,
        m: Measure,
    ) -> Outcome {
        if self.source.is_none() {
            self.source = Some(self.first_source(over, library));
        }
        let mut outcome = Outcome::Open;
        let (title, answer) = self.words();
        let for_operation = matches!(self.target, For::Operation(..));
        // Asked for until it is there: the first frame is drawn unseen, to size
        // the window, when nothing in it can have the keyboard, and a field
        // lets go of it in the frame of a click elsewhere.
        let opening = self.opening;
        if ctx.memory(|m| m.has_focus(search_field())) {
            (self.to_search, self.opening) = (false, false);
        } else if self.to_search {
            ctx.memory_mut(|m| m.request_focus(search_field()));
        }
        // Before the search field is drawn, which has keys of its own: Escape
        // in it empties it, and closes the picker once it is empty.
        let key = list::keys(ctx, search_field(), true);
        let escaped = self.filters.words.is_empty()
            && ctx.memory(|m| m.has_focus(search_field()))
            && ctx.input(|i| i.key_pressed(egui::Key::Escape));
        // A tool double-clicked is taken, as Enter takes the one chosen.
        let take = std::cell::Cell::new(key == Some(Key::Use));
        let screen = ctx.content_rect().size() - egui::vec2(64.0, 170.0);
        let body = egui::vec2(screen.x.clamp(640.0, 1160.0), screen.y.clamp(240.0, 600.0));
        let modal = egui::Modal::new(egui::Id::new("tool-picker"))
            .frame(widgets::window_frame(&ctx.global_style()));
        let modal = modal.show(ctx, |ui| {
            // A fixed size throughout. The tool's picture fills the width it is
            // given and a divider the height, and a window sizes itself to what it
            // holds, so anything left free would grow the window every frame.
            ui.set_width(body.x);
            // Drawn in the body, answered in the footer.
            let picked = std::cell::RefCell::new(None);
            widgets::dialog(
                ui,
                &title,
                |ui| {
                    let row = egui::Layout::left_to_right(egui::Align::Min);
                    ui.allocate_ui_with_layout(body, row, |ui| {
                        ui.set_min_size(body);
                        if self.columns(ui, over, library, m, (body, key, opening)) {
                            take.set(true);
                        }
                    });
                    let found = self.picked(over.job, library);
                    let old = found.as_ref().is_some_and(|p| self.is_the_old(over.job, p));
                    picked.replace(Some((
                        (found, old),
                        self.preset.clone(),
                        matches!(self.chosen, Some(Chosen::Library(..))),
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
                    if (r.clicked() || take.get())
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
                        // Cut short in a narrow window, whole on hover.
                        let said = "This tool is in the tool library. Change it in the Tools \
                                    window, and the change applies to every job that uses it.";
                        ui.add(egui::Label::new(hint_text(said)).truncate());
                    }
                },
            );
        });
        if outcome == Outcome::Open && (escaped || modal.should_close()) {
            outcome = Outcome::Cancelled;
        }
        outcome
    }

    /// The picker's three columns, `body` in all: where the tools are, the
    /// tools, and the one chosen. `key` is pressed for the list, and it is
    /// `opening` the first time. Whether a tool was double-clicked.
    fn columns(
        &mut self,
        ui: &mut egui::Ui,
        over: &Over<'_>,
        library: &Folder,
        m: Measure,
        (body, key, opening): (egui::Vec2, Option<Key>, bool),
    ) -> bool {
        let op = self.operation(over.job);
        let cannot = |tool: &ToolSpec| op.as_ref().and_then(|op| op.cannot_use(tool));
        let (on_machine, not_in_library) = Self::on_machine(over, library);
        let of_job = Self::of_job(over);
        let of_library = Self::of_library(over, library);
        let wanted = |t: &&Listed<'_>| {
            self.filters.wants(t) && !(self.only_usable && cannot(t.tool).is_some())
        };
        let in_job = of_job.iter().filter(wanted).count();
        let machine = over
            .loaded()
            .map(|(name, _)| (name, on_machine.iter().filter(wanted).count()));
        let found: Vec<_> = of_library.iter().filter(wanted).cloned().collect();
        let counts = list::counts(&found);

        let column = |ui: &mut egui::Ui, width: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
            ui.vertical(|ui| {
                ui.set_width(width);
                add(ui);
            });
        };
        let mut double = false;
        column(ui, FOLDERS, &mut |ui| {
            egui::ScrollArea::vertical()
                .id_salt("picker-sources")
                .max_height(body.y)
                .show(ui, |ui| {
                    self.sources(ui, (machine, over.job.map(|_| in_job)), library, &counts);
                });
        });
        ui.separator();
        // The two dividers, and the gaps either side of them.
        let gaps = 2.0 * (6.0 + 2.0 * ui.spacing().item_spacing.x);
        column(ui, body.x - FOLDERS - ABOUT - gaps, &mut |ui| {
            let mut rows = match &self.source {
                Some(Source::Machine) => on_machine.clone(),
                Some(Source::Job) => of_job.clone(),
                Some(Source::Library(path)) => {
                    let mut rows = of_library.clone();
                    rows.retain(|t| t.folder.starts_with(path));
                    rows
                }
                None => Vec::new(),
            };
            self.filters
                .search(ui, search_field(), ui.available_width());
            ui.add_space(theme::SPACE_2);
            self.filters.choices(ui, "picker", &rows);
            let unusable = rows.iter().filter(|t| cannot(t.tool).is_some()).count();
            if unusable > 0 {
                let text = format!("Hide tools this operation can't use ({unusable})");
                choice::toggle(ui, &mut self.only_usable, &text);
                if self.only_usable {
                    rows.retain(|t| cannot(t.tool).is_none());
                }
            }
            let all = rows.len();
            rows.retain(|t| self.filters.wants(t));
            ui.horizontal(|ui| {
                ui.set_min_height(theme::CONTROL_SM);
                self.filters.tally(ui, rows.len(), all);
            });
            if self.source == Some(Source::Machine) && not_in_library > 0 {
                let text = match not_in_library {
                    1 => "1 loaded tool is not listed, because it is not in the tool library."
                        .to_string(),
                    n => format!(
                        "{n} loaded tools are not listed, because they are not in the tool library."
                    ),
                };
                ui.label(hint_text(&text));
            }
            if rows.is_empty() {
                self.nothing(ui, all, found.len());
            } else {
                double |= self.table(ui, over, library, m, (rows, &cannot, key, opening));
            }
        });
        ui.separator();
        column(ui, ABOUT, &mut |ui| {
            egui::ScrollArea::vertical()
                .id_salt("picker-about")
                .max_height(body.y)
                .show(ui, |ui| self.about(ui, over, library, &cannot, m));
        });
        double
    }

    /// What is said of the tool chosen: its picture, its name and what it is,
    /// why the operation cannot use it where it cannot, and its presets.
    fn about(
        &mut self,
        ui: &mut egui::Ui,
        over: &Over<'_>,
        library: &Folder,
        cannot: &dyn Fn(&ToolSpec) -> Option<&'static str>,
        m: Measure,
    ) {
        let Some((name, tool)) = self.chosen_tool(over.job, library) else {
            ui.label(hint_text("Choose a tool to see it."));
            return;
        };
        ui.label(widgets::medium(name, theme::TEXT_MD).color(theme::egui_color(theme::text_1())));
        if !tool.comment.is_empty() {
            ui.label(hint_text(&tool.comment));
        }
        if let Some(why) = cannot(tool) {
            let why = format!("This operation can't use it: {why}.");
            ui.label(egui::RichText::new(why).color(widgets::Level::Warn.color()));
        }
        ui.add_space(theme::SPACE_2);
        paint_tool(ui, tool, None, m);
        ui.add_space(theme::SPACE_3);
        let length = |v: Option<f64>| v.map(|v| m.length_trimmed(v));
        let facts = [
            ("Type", Some(kind_name(tool.kind).to_string())),
            ("Size", Some(list::Size::of(tool.diameter).to_string())),
            ("Flutes", tool.flutes.map(|n| n.to_string())),
            ("Cutting length", length(tool.flute_length)),
            ("Shank", length(tool.shank_diameter)),
            ("Maker", tool.vendor.clone()),
        ];
        egui::Grid::new("picker-facts")
            .num_columns(2)
            .spacing([theme::SPACE_4, theme::SPACE_2])
            .show(ui, |ui| {
                for (what, value) in facts {
                    if let Some(value) = value {
                        ui.label(hint_text(what));
                        ui.add(egui::Label::new(value).truncate());
                        ui.end_row();
                    }
                }
            });
        if let (For::Operation(_, setup, _), Some(job)) = (self.target.clone(), over.job) {
            ui.add_space(theme::SPACE_3);
            self.preset_choice(ui, tool, made_in(job, &setup));
        }
    }

    /// Where the tools are: the machine, by name, and the job, each with how
    /// many it has listed, where there is one, and the library's folders, with
    /// how many each has.
    fn sources(
        &mut self,
        ui: &mut egui::Ui,
        (machine, job): (Option<(&str, usize)>, Option<usize>),
        library: &Folder,
        counts: &std::collections::HashMap<FolderPath, usize>,
    ) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let machine = machine.map(|(name, n)| (format!("On {name}"), n, Source::Machine));
        let job = job.map(|n| ("In this job".to_string(), n, Source::Job));
        let above = machine.is_some() || job.is_some();
        for (name, n, source) in machine.into_iter().chain(job) {
            if source_row(ui, 0, &name, n, self.source.as_ref() == Some(&source)) {
                self.source = Some(source);
                self.to_search = true;
            }
        }
        if above {
            ui.add_space(theme::SPACE_3);
        }
        // The person's own folders, then the System library.
        let mut paths = library.folder_paths();
        paths.sort_by_key(|p| p.first().is_some_and(|top| top == SYSTEM));
        for path in paths {
            let name = path.last().map_or("Tool library", String::as_str);
            let n = counts.get(&path).copied().unwrap_or(0);
            let here = matches!(&self.source, Some(Source::Library(at)) if *at == path);
            if source_row(ui, path.len(), name, n, here) {
                self.source = Some(Source::Library(path));
                self.to_search = true;
            }
        }
    }

    /// The library's tools loaded in the job's machine, each with the number
    /// its tool table has it under: the tool the entry is of by its id, or else
    /// the first of its name and shape. And how many entries the library has no
    /// tool for.
    fn on_machine<'a>(over: &Over<'a>, library: &'a Folder) -> (Vec<Listed<'a>>, usize) {
        let Some((_, machine)) = over.loaded() else {
            return (Vec::new(), 0);
        };
        let every = library.walk();
        let of = |held: &TableTool| {
            let by_id = every
                .iter()
                .find(|(_, _, t)| held.id.is_some() && held.id == t.id);
            by_id.or_else(|| every.iter().find(|(_, name, t)| held.holds(name, t)))
        };
        let listed: Vec<_> = machine
            .tool_table
            .iter()
            .filter_map(|(number, held)| {
                let (folder, name, tool) = of(held)?;
                Some(Listed {
                    folder: folder.clone(),
                    name,
                    tool,
                    number: Some(*number),
                })
            })
            .collect();
        let missing = machine.tool_table.len() - listed.len();
        (listed, missing)
    }

    /// The job's tools, each with its number on the machine, where one is
    /// chosen.
    fn of_job<'a>(over: &Over<'a>) -> Vec<Listed<'a>> {
        let Some(job) = over.job else {
            return Vec::new();
        };
        let machine = over.in_job();
        let numbers = machine
            .map(|m| job.tool_numbers_on(Some(m)))
            .unwrap_or_default();
        job.tools
            .iter()
            .map(|(name, tool)| Listed {
                folder: Vec::new(),
                name,
                tool,
                number: numbers.get(name.as_str()).map(|n| n.number),
            })
            .collect()
    }

    /// The library's tools, each with its number in the machine's tool table.
    fn of_library<'a>(over: &Over<'a>, library: &'a Folder) -> Vec<Listed<'a>> {
        let machine = over.machine();
        let every = library.walk().into_iter();
        every
            .map(|(folder, name, tool)| Listed {
                folder,
                name,
                tool,
                number: machine.and_then(|m| m.loaded_as(name, tool)),
            })
            .collect()
    }

    /// What shows in place of the table where no tool of the source's `all` is
    /// listed: why, and the way to the `found` of the library that would be.
    fn nothing(&mut self, ui: &mut egui::Ui, all: usize, found: usize) {
        let (title, detail) = match (&self.source, all) {
            (_, 1..) => (
                "Nothing matches",
                "No tool here matches your search and filters.",
            ),
            (Some(Source::Machine), _) => (
                "No tools to use",
                "This operation can't use any tool loaded in this machine.",
            ),
            (Some(Source::Job), _) => ("No tools in this job", "Choose one from the tool library."),
            _ => ("No tools here", "Add them in the Tools window."),
        };
        let whole = Some(Source::Library(Vec::new()));
        let mut show = false;
        widgets::empty_state(ui, Icon::Search, title, detail, |ui| {
            if found > 0 && self.source != whole {
                let text = format!("Show {found} in the tool library");
                show = widgets::button(ui, Variant::Secondary, Size::Md, None, &text).clicked();
            }
        });
        if show {
            self.source = whole;
        }
    }

    /// The table of `rows`, those the operation `cannot` use quiet, with `key`
    /// pressed for it. Clicking one chooses it; whether one was double-clicked.
    #[allow(clippy::type_complexity)]
    fn table(
        &mut self,
        ui: &mut egui::Ui,
        over: &Over<'_>,
        library: &Folder,
        m: Measure,
        (mut rows, cannot, key, opening): (
            Vec<Listed<'_>>,
            &dyn Fn(&ToolSpec) -> Option<&'static str>,
            Option<Key>,
            bool,
        ),
    ) -> bool {
        let Some(source) = self.source.clone() else {
            return false;
        };
        let was = ui
            .data(|d| d.get_temp::<Order>(kept_order()))
            .unwrap_or(Order::by(Column::Number));
        let mut order = was;
        order.sort(&mut rows);
        let is = |t: &Listed<'_>| {
            let chosen = self.chosen.as_ref();
            chosen.is_some_and(|c| c.is(t, &source, over.job))
        };
        let at = rows.iter().position(is);
        let to = key.and_then(|k| list::step(k, at, rows.len()));
        let mut clicked = to;
        let mut double = false;

        // The columns there is room for, beside the name.
        let wide = ui.available_width() >= 480.0;
        let with_number = rows.iter().any(|t| t.number.is_some());
        let with_folder = wide
            && matches!(source, Source::Library(_))
            && rows.iter().any(|t| !t.folder.is_empty());
        let right = egui::Layout::right_to_left(egui::Align::Center);
        let exact = egui_extras::Column::exact;
        let mut table = tool_table(ui, "picker-tools", egui::Sense::click()).auto_shrink(false);
        if with_number {
            table = table.column(exact(48.0));
        }
        table = table
            .column(egui_extras::Column::remainder().at_least(120.0).clip(true))
            .column(exact(72.0).clip(true))
            .column(exact(60.0));
        if wide {
            table = table.column(exact(68.0));
        }
        if with_folder {
            table = table.column(exact(112.0).clip(true));
        }
        if let Some(row) = to.or(at.filter(|_| opening)) {
            table = table.scroll_to_row(row, Some(egui::Align::Center));
        }
        table
            .header(theme::CONTROL_MD, |mut header| {
                let order = &mut order;
                if with_number {
                    header.col(|ui| {
                        ui.add_space(theme::SPACE_3);
                        column_header(ui, "T", None, Column::Number, order, false);
                    });
                }
                header.col(|ui| {
                    if !with_number {
                        ui.add_space(theme::SPACE_3);
                    }
                    column_header(ui, "Name", None, Column::Name, order, false);
                });
                header.col(|ui| column_header(ui, "Type", None, Column::Type, order, false));
                header.col(|ui| column_header(ui, "Ø", Some(m.unit()), Column::Size, order, true));
                if wide {
                    header.col(|ui| {
                        column_header(ui, "Flutes", None, Column::Flutes, order, true);
                    });
                }
                if with_folder {
                    header.col(|ui| {
                        ui.add_space(theme::SPACE_3);
                        column_header(ui, "Folder", None, Column::Folder, order, false);
                    });
                }
            })
            .body(|body| {
                body.rows(ROW, rows.len(), |mut row| {
                    let i = row.index();
                    let Some(listed) = rows.get(i) else {
                        return;
                    };
                    let tool = listed.tool;
                    let chosen = at == Some(i);
                    let why = cannot(tool);
                    row.set_selected(chosen);
                    if with_number {
                        row.col(|ui| {
                            selected_edge(ui, chosen);
                            if let Some(n) = listed.number {
                                ui.add(number(format!("T{n}")).selectable(false));
                            }
                        });
                    }
                    row.col(|ui| {
                        if !with_number {
                            selected_edge(ui, chosen);
                        }
                        tool_cell(ui, listed.name, tool, chosen, why.is_some());
                    });
                    row.col(|ui| {
                        ui.add(dim(kind_name(tool.kind).to_string()).selectable(false));
                    });
                    row.col(|ui| {
                        ui.with_layout(right, |ui| {
                            ui.add(number(m.number(tool.diameter, 2)).selectable(false))
                        });
                    });
                    if wide {
                        row.col(|ui| {
                            let n = tool.flutes.map_or_else(|| "–".into(), |f| f.to_string());
                            ui.with_layout(right, |ui| ui.add(number(n).selectable(false)));
                        });
                    }
                    if with_folder {
                        row.col(|ui| {
                            folder_cell(ui, &listed.folder);
                        });
                    }
                    let mut r = row.response();
                    if let Some(why) = why {
                        r = r.on_hover_text(format!("This operation can't use it: {why}."));
                    }
                    if r.clicked() {
                        clicked = Some(i);
                    }
                    double |= r.double_clicked();
                });
            });
        if order != was {
            ui.data_mut(|d| d.insert_temp(kept_order(), order));
        }
        if let Some((i, t)) = clicked.and_then(|i| Some((i, rows.get(i)?))) {
            self.to_search = true;
            let name = t.name.to_string();
            let chosen = if source == Source::Job {
                Chosen::Job(name)
            } else {
                Chosen::Library(t.folder.clone(), name)
            };
            // Chosen again, as by the second click of two, its preset stays.
            if at != Some(i) {
                self.chosen = Some(chosen);
                self.preset = match (&self.target, over.job) {
                    (For::Operation(_, setup, _), Some(job)) => {
                        let (material, machine) = made_in(job, setup);
                        self.chosen_tool(over.job, library)
                            .and_then(|(_, t)| presets::choose(t, material, machine))
                            .map(|t| t.preset.name.clone())
                    }
                    _ => None,
                };
            }
        }
        double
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

    /// The tool chosen, and its name, while it is still there.
    fn chosen_tool<'a>(
        &self,
        job: Option<&'a Job>,
        library: &'a Folder,
    ) -> Option<(&'a str, &'a ToolSpec)> {
        let (tools, name) = match self.chosen.as_ref()? {
            Chosen::Job(name) => (&job?.tools, name),
            Chosen::Library(folder, name) => (&library.at(folder)?.tools, name),
        };
        let (name, tool) = tools.get_key_value(name)?;
        Some((name, tool))
    }

    fn picked(&self, job: Option<&Job>, library: &Folder) -> Option<Picked> {
        let (name, tool) = self.chosen_tool(job, library)?;
        Some(match self.chosen.as_ref()? {
            Chosen::Job(_) => Picked::Job(name.to_string()),
            Chosen::Library(folder, _) => {
                Picked::Library(folder.clone(), name.to_string(), Box::new(tool.clone()))
            }
        })
    }
}

/// A place tools are taken from, as a row of the list of them, `deep` folders
/// in: its name and how many tools it has listed, quiet where that is none.
/// Whether it was clicked.
fn source_row(ui: &mut egui::Ui, deep: usize, name: &str, count: usize, on: bool) -> bool {
    let size = egui::vec2(ui.available_width(), theme::CONTROL_SM + 2.0);
    let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click());
    let said = format!("{name} ({count})");
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, &said));
    widgets::list_row_background(ui, rect, on, r.hovered());
    // A few folders deep at most.
    #[allow(clippy::cast_precision_loss)]
    let indent = theme::SPACE_3 + deep as f32 * theme::SPACE_4;
    let inner = rect.with_min_x(rect.left() + indent);
    let right = egui::Layout::right_to_left(egui::Align::Center);
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(right));
    row.add_space(theme::SPACE_3);
    let quiet = theme::egui_color(theme::text_4());
    row.add(
        egui::Label::new(widgets::mono(count.to_string(), theme::TEXT_XS).color(quiet))
            .selectable(false),
    );
    let color = match (on, count) {
        (true, _) => theme::text_1(),
        (_, 0) => theme::text_4(),
        _ => theme::text_2(),
    };
    row.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        let name = egui::RichText::new(name).color(theme::egui_color(color));
        ui.add(egui::Label::new(name).truncate().selectable(false));
    });
    r.clicked()
}
