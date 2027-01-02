//! An operation's panel, on tabs: the tool it cuts with ([`tool`]), its
//! geometry, what it is kept to, what it cuts round and what is picked
//! ([`geometry`]) with the faces it machines and avoids ([`surfaces`]), its
//! heights ([`heights`]), its passes ([`passes`]), and how the tool goes into
//! the stock, onto its passes and between them ([`entry_travel`]).

mod entry_travel;
mod geometry;
pub(in crate::properties) mod heights;
mod passes;
mod surfaces;
mod tool;

pub use heights::HeightPlanes;

use camcraft_job::entries;
use camcraft_job::metal::Metal;
use camcraft_job::{
    Finishing, Leads, LengthUnit, Operation, Resolved, StockToLeave, StrategySpec, ToolKind,
    ToolSpec, named, starting,
};
use camcraft_session::library::follow::Libraries;
use eframe::egui;

use super::{PropAction, ViewPicks, cannot_generate, header};
use crate::browser::strategy_label;
use crate::document::{Document, Selection};
use crate::picking::slots::Slot;
use camcraft_ui::form::Form;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Tab, form};

/// What `entry`'s setting left out is, in its entry's words ([`entries`]),
/// the same for every operation: the panel says these, and what they come
/// to after.
fn words_of(entry: &entries::Entry) -> &'static str {
    entry.words().unwrap_or_default()
}

/// Which tab an operation shows: the same for every operation, so moving between
/// them keeps the place.
const TAB: &str = "operation-tab";

/// The diameter a value of the tool's stands for before a tool is chosen: a
/// usual router bit's, 6 mm.
const ASSUMED_DIAMETER: f64 = 6.0;

/// What stands in for `op`'s tool before one is chosen: a usual router
/// bit's size, [`ASSUMED_DIAMETER`] across, of a kind its strategy cuts
/// with: a 90° V for an engraving or a 2D chamfer, a thread mill for a
/// thread, and a flat for the rest.
fn stand_in_tool(op: &Operation) -> ToolSpec {
    let kind = match op.strategy {
        StrategySpec::Engrave { .. } | StrategySpec::Chamfer2d { .. } => ToolKind::Cone,
        StrategySpec::Thread { .. } => ToolKind::ThreadMill,
        _ => ToolKind::Flat,
    };
    ToolSpec {
        kind,
        diameter: ASSUMED_DIAMETER,
        angle: (kind == ToolKind::Cone).then_some(90.0),
        ..ToolSpec::default()
    }
}

/// Every value `op`'s run would use, as the panel shows what a setting left
/// out comes to: resolved for its tool, `spec`, or before one is chosen for
/// [`stand_in_tool`]'s, on the machine `setup` is made for.
fn resolve_for(doc: &Document, setup: &str, op: &Operation, spec: Option<&ToolSpec>) -> Resolved {
    let (_, machine) = doc.made_in(setup);
    let machine = machine.map(|(_, m)| m);
    match spec {
        Some(tool) => op.resolve(tool, &doc.job, machine),
        None => op.resolve(&stand_in_tool(op), &doc.job, machine),
    }
}

/// What a value left out comes to, as said beside its field: `what`, its
/// rule in words, and where it is `shown`, with a tool chosen, the `length`
/// it comes to.
fn left_out(m: Measure, shown: bool, length: f64, what: &str) -> String {
    if shown {
        format!("{what}: {}", m.length(length, 2))
    } else {
        what.to_string()
    }
}

/// What `entry`'s setting of `op` left out is, in its entry's words
/// ([`entries`]): the panel says these, and what they come to after.
fn said(entry: &entries::Entry, op: &Operation) -> String {
    entry.left_out_words(op).unwrap_or_default()
}

/// An operation's tabs, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationTab {
    /// The tool it cuts with, and its speeds and feeds.
    Tool,
    /// What it is kept to.
    Geometry,
    /// Its heights: while this shows, the view draws them as planes.
    Heights,
    /// Its passes.
    Passes,
    /// How the tool goes into the stock, onto its passes and between them.
    EntryTravel,
}

const TABS: [OperationTab; 5] = [
    OperationTab::Tool,
    OperationTab::Geometry,
    OperationTab::Heights,
    OperationTab::Passes,
    OperationTab::EntryTravel,
];

/// The tab an operation's setting is on, by its place (`passes.stepover`), as
/// its entry says ([`entries::tab_of`]): the feeds and speeds on Tool, what
/// it is kept to on Geometry, and so on. One no tab draws (its name, its
/// strategy, whether it is on) is taken to Passes.
pub fn tab_of(setting: &str) -> OperationTab {
    match entries::tab_of(setting) {
        Some(entries::Tab::Tool) => OperationTab::Tool,
        Some(entries::Tab::Geometry) => OperationTab::Geometry,
        Some(entries::Tab::Heights) => OperationTab::Heights,
        Some(entries::Tab::EntryTravel) => OperationTab::EntryTravel,
        Some(entries::Tab::Passes) | None => OperationTab::Passes,
    }
}

/// Show the tab of an operation's that has `setting` on it ([`tab_of`]),
/// the next time an operation's panel is drawn.
pub fn show_tab_of(ctx: &egui::Context, setting: &str) {
    let tab = tab_of(setting);
    if let Some(page) = TABS.iter().position(|t| *t == tab) {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(TAB), page));
    }
}

/// `def`, an operation's default, with each optional group `op` has given as
/// ticking it starts it in a job in `unit`: a pocket's finishing
/// passes, leads and levels, each as its box makes it; and each of its
/// surface groups as Add group starts it, with its own action and faces.
fn started(op: &Operation, def: &Operation, unit: LengthUnit) -> Operation {
    let mut started = def.clone();
    started.surfaces.groups = op
        .surfaces
        .groups
        .iter()
        .map(|g| surfaces::new_group(g.action, g.faces.clone()))
        .collect();
    let (passes, linking) = (&mut started.passes, &mut started.linking);
    if op.passes.finishing.is_some() && passes.finishing.is_none() {
        passes.finishing = Some(Finishing::default());
    }
    if op.linking.leads.is_some() && linking.leads.is_none() {
        linking.leads = Some(Leads::default());
    }
    if op.passes.stepdown.is_some() && passes.stepdown.is_none() {
        passes.stepdown = Some(passes::starting_stepdown(op, unit));
    }
    started
}

/// What a new operation starts with in `metal`, as its panel says it, in
/// `m`: the defaults its settings show as changed from, and go back to, are
/// these ([`Operation::fit_metal`](camcraft_job::Operation::fit_metal)).
fn metal_defaults(metal: &Metal, rough_conventional: bool, drilling: bool, m: Measure) -> String {
    if drilling {
        return format!(
            "Its defaults are for {}. Each hole is pecked as its depth needs, and a hole through \
             is drilled past its far face.",
            named(metal.kind, metal.grade)
        );
    }
    let conventional = if rough_conventional {
        ". Roughing cuts conventional, as its machine is set to"
    } else {
        ""
    };
    format!(
        "Its defaults are for {}. The tool goes into the stock down a helix or a ramp, no \
         steeper than {}°, and roughing leaves {}{conventional}.",
        named(metal.kind, metal.grade),
        metal.ramp,
        m.length_trimmed(starting::METAL_STOCK_TO_LEAVE.of(m.length_unit()))
    )
}

/// Operation `index` of `setup`'s panel. Which of its tabs shows, if it has one to
/// show.
pub(super) fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    m: Measure,
    (setup, index): (&str, usize),
    (picks, libraries): (ViewPicks<'_>, &Libraries<'_>),
    actions: &mut Vec<PropAction>,
) -> Option<OperationTab> {
    if doc.setup(setup).is_none() {
        doc.select(Selection::Setups);
        return None;
    }
    let Some(current) = doc.operation(setup, index).map(|o| o.name.clone()) else {
        doc.select(Selection::Setup(setup.to_string()));
        return None;
    };
    let id = ui.id().with(("operation", setup, index));
    let what = Selection::Operation(setup.to_string(), index);
    // Renamed, it is drawn again under its new name at once.
    header(ui, "Operation", id, &current, (doc, what));
    cannot_generate(ui, doc, setup);
    let op = doc.operation(setup, index)?;
    form(ui, id.with("strategy"), |ui| {
        widgets::key_label(ui, "Strategy");
        ui.label(strategy_label(&op.strategy));
        ui.end_row();
    });
    // Offered under Untested, and opened, edited and run as any other.
    if !op.strategy.reviewed() {
        widgets::hint(ui, &crate::browser::untested_note());
    }
    // Kept by the setup located on the pins whose holes it bores.
    if let Some(located) = &op.locates {
        widgets::hint(
            ui,
            &format!(
                "This operation bores the holes for the dowel pins that '{located}' is \
                 located on. Where the holes go, how wide and how deep follow that setup's \
                 Locate by settings. Deleting it locates '{located}' by the edges."
            ),
        );
    }
    // In a metal, what its settings go back to is the metal's.
    let made_for = doc.made_for(setup);
    // What stands in for a preset where the tool has none: the metal's.
    let stand_in = camcraft_job::StandIn::of(made_for.metal);
    if let Some(metal) = made_for.metal {
        let drilling = matches!(op.strategy, StrategySpec::Drill { .. });
        widgets::hint(
            ui,
            &metal_defaults(metal, made_for.rough_conventional, drilling, m),
        );
    }
    ui.add_space(theme::SPACE_3);

    let tool_name = op.tool.clone();
    let spec = doc.job.tool_for(op);
    let on = doc.shown_machine_of(setup);
    let tool_trouble = spec.is_none()
        || tool_name
            .as_deref()
            .zip(on.as_deref())
            .is_some_and(|(t, m)| doc.number_clash(m, t).is_some());
    let diameter = spec.map(|t| t.diameter);
    // Which way the spindle turns, clockwise before a tool is chosen.
    let spindle = spec.map(|t| t.spindle).unwrap_or_default();
    // How far below zero its stock to leave may go: the tool's to say.
    let least = spec.map_or(
        StockToLeave {
            radial: f64::NEG_INFINITY,
            axial: f64::NEG_INFINITY,
        },
        |t| op.least_stock_to_leave(t),
    );
    let lost = picks.shown.is_some_and(|s| {
        s.faces
            .iter()
            .chain(&s.edges)
            .chain(s.groups.iter().flatten())
            .any(Result::is_err)
            || s.boundary.as_ref().is_some_and(Result::is_err)
    });
    let tabs = [
        Tab::new(entries::Tab::Tool.name()).flagged(tool_trouble),
        Tab::new(entries::Tab::Geometry.name()).flagged(lost),
        Tab::new(entries::Tab::Heights.name()),
        Tab::new(entries::Tab::Passes.name()),
        Tab::new(entries::Tab::EntryTravel.name()),
    ];
    // Picking faces or edges starts on the tab that lists them.
    let geometry_tab = TABS.iter().position(|t| *t == OperationTab::Geometry);
    let picking = geometry_tab.filter(|_| {
        matches!(
            picks.armed,
            Some(
                Slot::Faces { .. }
                    | Slot::Edges { .. }
                    | Slot::Curves { .. }
                    | Slot::Chains { .. }
                    | Slot::GroupFaces { .. }
            )
        )
    });
    let page = widgets::remembered_tabs(ui, egui::Id::new(TAB), &tabs, 0, picking);
    // Another tab chosen while picking stops it: what is picked is out of sight.
    if picking.is_some_and(|p| p != page) {
        actions.push(PropAction::Disarm);
    }
    let page = TABS.get(page).copied().unwrap_or(OperationTab::EntryTravel);
    // What each value comes to as the run would use it, worked out once.
    let resolved = doc
        .operation(setup, index)
        .map(|op| resolve_for(doc, setup, op, doc.job.tool_for(op)))?;
    // What each setting shows as changed from, and goes back to: a new
    // operation's, and inside each optional group it has given, what giving
    // it starts it as.
    let def = doc.operation_defaults(setup, index)?;
    let started = doc
        .operation(setup, index)
        .map(|op| started(op, &def, m.length_unit()))?;
    // Each tab's form: its settings against those, and a formula able to be
    // kept in each number.
    let of = camcraft_job::ExpressionOf::Operation {
        setup: setup.to_string(),
        index,
    };
    let formulas = doc.operation(setup, index).map(|op| {
        camcraft_ui::formulas::of(&doc.job, doc.faults_of(&of), op, doc.job.tool_for(op), m)
    })?;
    let form = |op: &Operation| {
        Form::of(op, &def)
            .started(&started)
            .formulas(formulas.clone())
    };
    match page {
        OperationTab::Tool => {
            let tool_name = tool_name.as_deref();
            tool::tool(
                ui,
                doc,
                (m, libraries),
                (setup, index),
                (tool_name, &resolved, &started),
                actions,
            );
        }
        OperationTab::Geometry => {
            let op = doc.operation_mut(setup, index)?;
            let mut d = form(op);
            let gone = geometry::geometry(
                ui,
                (&mut d, op),
                m,
                (setup, index),
                diameter,
                picks,
                actions,
            );
            d.apply(op);
            if let Some(group) = gone {
                op.remove_surface_group(group);
            }
        }
        OperationTab::Heights => {
            let op = doc.operation_mut(setup, index)?;
            let mut d = form(op);
            heights::heights(ui, &mut d, m, op);
            d.apply(op);
        }
        OperationTab::Passes => {
            // Its feeds may be eased against the grain only where the stock
            // gives one: never in a metal, which has none.
            let grained = made_for.metal.is_none()
                && doc
                    .setup(setup)
                    .is_some_and(|s| doc.job.grain_of(s).is_some());
            let op = doc.operation_mut(setup, index)?;
            let mut d = form(op);
            passes::passes(
                ui,
                m,
                (op, &resolved),
                &mut d,
                (least, diameter, spindle, stand_in),
                grained,
            );
            d.apply(op);
        }
        OperationTab::EntryTravel => {
            let op = doc.operation_mut(setup, index)?;
            let mut d = form(op);
            entry_travel::entry_travel(ui, m, (op, &resolved), &mut d, diameter);
            d.apply(op);
        }
    }
    Some(page)
}
