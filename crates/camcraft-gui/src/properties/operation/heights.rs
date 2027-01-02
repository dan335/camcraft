//! An operation's Heights tab, and its heights drawn in the view as planes
//! while the tab shows.

use camcraft_engine::setup::Prepared;
use camcraft_engine::setup::features;
use camcraft_job::entries::{self, Entry, Range};
use camcraft_job::quantity::Quantity;
use camcraft_job::{
    Curves, Height, HeightContext, HeightRef, Heights, HeightsUsed, Links, Operation, Outline,
    Retraction, StrategySpec,
};
use eframe::egui;
use glam::DVec2;

use super::OperationTab;
use crate::document::{Document, Selection};
use crate::worker::DocId;
use camcraft_ui::field::{self, choice};
use camcraft_ui::form::Form;
use camcraft_ui::help::topics::heights as ht;
use camcraft_ui::measure::Measure;
use camcraft_ui::plane::PlaneKind;
use camcraft_ui::theme;
use camcraft_ui::widgets::{error, form, hint};
use camcraft_view::viewport::Plane;

/// Whether a 2D operation goes down to its picks without a Bottom: it has some,
/// and they are what it cuts round.
fn down_to_picks(op: &Operation) -> bool {
    let uses = op.strategy.uses();
    !op.selection.is_empty()
        && ((uses.outline && op.outline == Outline::Selection)
            || uses.curves == Some(Curves::Slots))
}

/// Whether `op` has a Retract height: a strategy that stays down goes no
/// higher, and a full retraction goes there, as a 2D chamfer's, which lifts
/// there between edges.
fn shows_retract(op: &Operation) -> bool {
    op.strategy.uses().stay_down || op.linking.retraction == Retraction::Full
}

pub(super) fn heights(ui: &mut egui::Ui, d: &mut Form<Operation>, m: Measure, op: &mut Operation) {
    let uses = op.strategy.uses();
    // Only a top or a bottom is measured from the picks, with some picked, and
    // never a drill's, whose holes each go to their own.
    let picks = op.can_measure_from_picks();
    let bottom = if down_to_picks(op) {
        uses.bottom.map(|_| HeightRef::Selection)
    } else {
        uses.bottom
    };
    // What a top or bottom left out is, in their entries' words.
    let top_absent = super::said(&entries::TOP, op);
    let bottom_absent = super::said(&entries::BOTTOM, op);
    form(ui, "heights", |ui| {
        d.row(ui, &ht::CLEARANCE, "heights.clearance", |ui| {
            let ids = ("clearance", setting(&entries::CLEARANCE_OFFSET));
            height_field(ui, m, ids, &mut op.heights.clearance, false);
        });
        if shows_retract(op) {
            d.row(ui, &ht::RETRACT, "heights.retract", |ui| {
                let ids = ("retract", setting(&entries::RETRACT_OFFSET));
                height_field(ui, m, ids, &mut op.heights.retract, false);
            });
        }
        if let Some(unset) = uses.top {
            d.row(ui, &ht::TOP, "heights.top", |ui| {
                let absent = &top_absent;
                let ids = ("geo-top", setting(&entries::TOP_OFFSET));
                optional_height(ui, m, ids, &mut op.heights.top, unset, absent, picks);
            });
        }
        if let Some(unset) = bottom {
            // Left unset, each hole goes down to its own bottom.
            let absent = &bottom_absent;
            d.row(ui, &ht::BOTTOM, "heights.bottom", |ui| {
                let ids = ("geo-bottom", setting(&entries::BOTTOM_OFFSET));
                optional_height(ui, m, ids, &mut op.heights.bottom, unset, absent, picks);
            });
        }
    });
    if let Some(why) = op.cannot_measure_from_picks() {
        error(ui, why);
    }
    ui.add_space(theme::SPACE_3);
    if let Some(about) = about(op) {
        hint(ui, about);
    }
    hint(
        ui,
        "The view shows each height as a plane across the stock.",
    );
}

/// The setting a height's offset is, and the range the job holds it to.
fn setting(entry: &Entry) -> (&'static str, Range) {
    (entry.path, entry.range().unwrap_or(Range::FINITE))
}

/// What `op`'s strategy makes of its heights, where it is not plain from them.
fn about(op: &Operation) -> Option<&'static str> {
    let uses = op.strategy.uses();
    match op.strategy {
        StrategySpec::Trace { .. } => Some(
            "It follows each picked edge at its own height, moved by the axial offset. \
             It has no Top or Bottom. With Lift to set to the Retract height, it goes up \
             there between passes.",
        ),
        StrategySpec::Chamfer2d { .. } => Some(
            "It chamfers each picked edge at its own height, the tip the chamfer's depth \
            and the tip offset below it. It has no Top or Bottom. It lifts to the \
            Retract height between edges.",
        ),
        StrategySpec::Engrave { .. } => Some(
            "It engraves each shape from its own top, the height of its picked rim or of \
            the walls round its picked floor, down to its depth, set on the Passes tab. It \
            has no Top or Bottom. With Lift to set to the Retract height, it goes up \
            there between shapes.",
        ),
        StrategySpec::Slot { .. } => Some(
            "Each slot is cut from the Top, the stock's top unless set, down to its own \
             floor, where its picked edges are. A Bottom set takes every slot there \
             instead.",
        ),
        _ if uses.links == Links::OverPart => Some(
            "It follows the part, trimmed to the Top and Bottom. Any part of a pass \
             above the Top or below the Bottom is not cut. Without them, it follows \
             the part all the way down.",
        ),
        StrategySpec::Contour { .. } => Some(
            "Without a Top or Bottom, its levels run from the part's top down to its \
             bottom.",
        ),
        StrategySpec::Ramp { .. } => Some(
            "Without a Top or Bottom, its levels run from the stock's top down to the \
             part's bottom. Each wall is cut down from the level above its top ring, \
             and it lifts to the Retract height between walls.",
        ),
        StrategySpec::Flat { .. } => Some(
            "Only the flats between the Top and Bottom are finished. Without them, \
             every flat of the part is finished.",
        ),
        StrategySpec::Drill { .. } => Some(
            "Each hole starts at its picked rim and goes down to its own bottom, where \
             its wall ends. A Bottom set \
             takes every hole there instead, and a hole whose bottom edge is picked \
             goes to that.",
        ),
        StrategySpec::Bore { .. } | StrategySpec::Circular { .. } => Some(
            "Each hole or boss is cut from the top of its picked wall down to the \
             bottom of it. A Top or Bottom set takes every one from or to there \
             instead.",
        ),
        StrategySpec::Thread { .. } => Some(
            "Each hole is threaded from the bottom of its picked wall to its top, with \
             its helical leads a little past each end. A Top or Bottom set takes every one from \
             or to there instead. It lifts to the Retract height between holes.",
        ),
        StrategySpec::Profile { .. }
        | StrategySpec::Pocket { .. }
        | StrategySpec::Adaptive2d { .. } => Some(
            "Without a Bottom, each area is cut down to the lowest point picked in \
             it, or to the part's bottom when nothing is picked. From the selection, \
             each area's Top and Bottom are the highest and lowest points picked in \
             it, plus the offset.",
        ),
        StrategySpec::Face { .. } => {
            Some("Without a Bottom, the stock is faced down to the part's top.")
        }
        _ => None,
    }
}

/// The selected operation's heights as planes across the stock, as the run will
/// resolve them, while the tab of it showing is its Heights. Resolving them finds
/// the picks a height may be measured from, which for a pick that is lost means
/// looking through every triangle, so they are worked out again only when
/// something they come from changes.
#[derive(Debug, Default)]
pub struct HeightPlanes {
    /// What they were worked out from, while they show.
    from: Option<PlanesFrom>,
    planes: Vec<Plane>,
}

/// Everything the planes are worked out from: the operation and its setup's
/// setup made ready, the tolerance the picks are found to, and the units they are
/// labelled in.
#[derive(Debug)]
struct PlanesFrom {
    doc: DocId,
    setup: String,
    index: usize,
    strategy: StrategySpec,
    outline: Outline,
    selection: camcraft_job::Selection,
    heights: Heights,
    ready: u64,
    tolerance: u64,
    measure: Measure,
}

/// An operation whose heights show: its setup and place, itself, and its setup
/// laid out.
struct Shown<'a> {
    setup: &'a str,
    index: usize,
    op: &'a Operation,
    prepared: &'a Prepared,
    ready: u64,
}

impl PlanesFrom {
    fn of(doc: &Document, m: Measure, s: &Shown<'_>) -> Self {
        Self {
            doc: doc.id,
            setup: s.setup.to_string(),
            index: s.index,
            strategy: s.op.strategy,
            outline: s.op.outline,
            selection: s.op.selection.clone(),
            heights: s.op.heights.clone(),
            ready: s.ready,
            tolerance: doc.job.tolerance.to_bits(),
            measure: m,
        }
    }

    /// Whether these are what `s` of `doc` is now, found without copying it:
    /// asked every frame.
    fn is(&self, doc: &Document, m: Measure, s: &Shown<'_>) -> bool {
        self.doc == doc.id
            && self.setup == s.setup
            && self.index == s.index
            && self.strategy == s.op.strategy
            && self.outline == s.op.outline
            && self.selection == s.op.selection
            && self.heights == s.op.heights
            && self.ready == s.ready
            && self.tolerance == doc.job.tolerance.to_bits()
            && self.measure == m
    }
}

impl HeightPlanes {
    /// The planes for `doc`'s selection while `tab`, the tab of it showing, is
    /// its Heights; none otherwise.
    pub fn update(&mut self, doc: &Document, m: Measure, tab: Option<OperationTab>) -> &[Plane] {
        match shown(doc, tab) {
            None => {
                self.from = None;
                self.planes.clear();
            }
            Some(s) if self.from.as_ref().is_some_and(|f| f.is(doc, m, &s)) => {}
            Some(s) => {
                self.planes = planes(doc, m, &s);
                self.from = Some(PlanesFrom::of(doc, m, &s));
            }
        }
        &self.planes
    }

    /// The planes as last worked out.
    pub fn planes(&self) -> &[Plane] {
        &self.planes
    }
}

/// The operation selected in `doc`, when `tab` is its Heights and its setup,
/// the one the view shows, is laid out.
fn shown(doc: &Document, tab: Option<OperationTab>) -> Option<Shown<'_>> {
    if tab != Some(OperationTab::Heights) {
        return None;
    }
    let Selection::Operation(setup, index) = &doc.selection else {
        return None;
    };
    if doc.shown_setup() != Some(setup.as_str()) {
        return None;
    }
    let ready = doc.setups.get(setup)?.ready.as_ref()?;
    Some(Shown {
        setup,
        index: *index,
        op: doc.operation(setup, *index)?,
        prepared: ready.prepared.as_ref().ok()?,
        ready: ready.key,
    })
}

/// `s`'s heights as planes across the stock.
fn planes(doc: &Document, m: Measure, s: &Shown<'_>) -> Vec<Plane> {
    let (op, prepared) = (s.op, s.prepared);
    let stock = prepared.stock_bounds();
    // How high the picks go, when a height is measured from them. One that
    // cannot be found leaves the height where it would be with none.
    let picked = if op.heights.measured_from_selection() || down_to_picks(op) {
        let bodies = doc
            .setup_index(s.setup)
            .map(|i| doc.bodies_of_setup(i))
            .unwrap_or_default();
        features::picks(&op.selection, prepared, &bodies, doc.job.tolerance)
            .ok()
            .flatten()
    } else {
        None
    };
    let ctx = HeightContext {
        picked,
        ..prepared.heights()
    };
    // A little past the stock, so a plane on its top does not hide its edges.
    let grow = 0.04 * (stock.max.x - stock.min.x).max(stock.max.y - stock.min.y);
    let (lo, hi) = (
        stock.min.truncate() - DVec2::splat(grow),
        stock.max.truncate() + DVec2::splat(grow),
    );
    let uses = op.strategy.uses();
    // A 2D operation's, over all its areas: each area's own are drawn with its
    // outline.
    // As its run resolves them.
    let used = HeightsUsed::of(op);
    let (top_z, bottom_z) = if uses.outline {
        used.levels_2d(&ctx, ctx.picked)
    } else {
        used.levels_3d(&ctx)
    };
    [
        (
            PlaneKind::Clearance,
            "Clearance",
            Some(op.heights.clearance.resolve(&ctx)),
        ),
        (
            PlaneKind::Retract,
            "Retract",
            shows_retract(op).then(|| op.heights.retract.resolve(&ctx)),
        ),
        (PlaneKind::Top, "Top", uses.top.map(|_| top_z)),
        (PlaneKind::Bottom, "Bottom", uses.bottom.map(|_| bottom_z)),
    ]
    .into_iter()
    .filter_map(|(kind, name, z)| {
        let z = z?;
        Some(Plane {
            kind,
            z,
            lo,
            hi,
            label: format!("{name}  Z {}", m.length(z, 2)),
        })
    })
    .collect()
}

/// A height, an offset from what it is measured from; from the picks too when
/// `picks`. One measured from them already keeps it on the list either way, so
/// it reads as what it is until changed. The offset is the setting at
/// `offset`, held to `range`, and may keep a formula.
pub(in crate::properties) fn height_field(
    ui: &mut egui::Ui,
    m: Measure,
    (id, (offset, range)): (&str, (&str, Range)),
    h: &mut Height,
    picks: bool,
) {
    let mut from = vec![
        HeightRef::StockTop,
        HeightRef::StockBottom,
        HeightRef::ModelTop,
        HeightRef::ModelBottom,
        HeightRef::Absolute,
    ];
    if picks || h.from_selection() {
        from.push(HeightRef::Selection);
    }
    // Two inputs in the room of one column: each as wide as what it holds.
    let pair = |ui: &mut egui::Ui| {
        ui.add(
            m.field(&mut h.offset, Quantity::Length)
                .within(range)
                .setting(offset),
        );
        ui.label("from");
        choice::select(ui, id, &mut h.reference, &from, |r| match r {
            HeightRef::StockTop => "stock top",
            HeightRef::StockBottom => "stock bottom",
            HeightRef::ModelTop => "model top",
            HeightRef::ModelBottom => "model bottom",
            HeightRef::Absolute => "work zero",
            HeightRef::Selection => "selection",
        });
    };
    field::narrow(ui, |ui| ui.horizontal(pair));
}

/// A top or bottom that need not be given: `default` when it is not, said as
/// `absent`, which it starts from when given. `picks` as [`height_field`]'s.
fn optional_height(
    ui: &mut egui::Ui,
    m: Measure,
    ids: (&str, (&str, Range)),
    h: &mut Option<Height>,
    default: HeightRef,
    absent: &str,
    picks: bool,
) {
    let start = Height {
        reference: default,
        offset: 0.0,
    };
    ui.horizontal(|ui| {
        choice::optional(ui, h, start, absent, |ui, h| {
            height_field(ui, m, ids, h, picks);
        });
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::document::with_plate;

    /// The planes follow the heights as they are edited, and what they are
    /// labelled in, though they are worked out again only when something
    /// changes; with the tab away, there are none.
    #[test]
    fn height_planes_follow_their_heights() {
        let (mut doc, setup) = with_plate();
        let op = doc
            .add_operation(&setup, StrategySpec::named("pocket-clearing").unwrap())
            .unwrap();
        doc.refresh_ready(&setup);
        let heights = Some(OperationTab::Heights);
        let mut planes = HeightPlanes::default();
        let clearance = |p: &[Plane]| {
            p.iter()
                .find(|p| p.kind == PlaneKind::Clearance)
                .unwrap()
                .clone()
        };
        let before = clearance(planes.update(&doc, Measure::Metric, heights));
        assert_eq!(planes.planes().len(), 4, "clearance, retract, top, bottom");
        assert_eq!(
            clearance(planes.update(&doc, Measure::Metric, heights)),
            before
        );

        doc.job.setups[0].operations[op].heights.clearance.offset += 5.0;
        let after = clearance(planes.update(&doc, Measure::Metric, heights));
        assert_eq!(after.z, before.z + 5.0);
        let inches = clearance(planes.update(&doc, Measure::Imperial, heights));
        assert_ne!(inches.label, after.label);

        assert!(
            planes
                .update(&doc, Measure::Metric, Some(OperationTab::Passes))
                .is_empty()
        );
        doc.select(Selection::Setup(setup));
        assert!(planes.update(&doc, Measure::Metric, heights).is_empty());
    }
}
