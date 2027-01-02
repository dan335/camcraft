//! An operation's Geometry tab: what it is kept to or cuts round, and what is
//! picked for it; then, for a 3D finish, the faces it machines and avoids
//! ([`surfaces`]).

use camcraft_job::entries;
use camcraft_job::{
    Boundary, Compensation, Containment, Curves, FeatureRef, Holes, MachiningBoundary, Operation,
    Outline, ProfileSide, StrategySpec,
};
use eframe::egui;

use super::surfaces;
use crate::picking::slots::{Kind, PickList, Slot};
use crate::properties::{PropAction, ViewPicks};
use camcraft_ui::field::{self, choice};
use camcraft_ui::form::Form;
use camcraft_ui::help::Help;
use camcraft_ui::help::topics::geometry as geo;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::typed;
use camcraft_ui::widgets::{self, Icon, Size, Variant, error, form, hint, list_row_background};

/// Operation `index` of `setup`, `op`, as far as what it cuts goes, with a tool
/// `diameter` across when it has one. The surface group to take out of it, if
/// one is ([`surfaces::surfaces`]).
pub(super) fn geometry(
    ui: &mut egui::Ui,
    (d, op): (&mut Form<Operation>, &mut Operation),
    m: Measure,
    (setup, index): (&str, usize),
    diameter: Option<f64>,
    picks: ViewPicks<'_>,
    actions: &mut Vec<PropAction>,
) -> Option<usize> {
    if matches!(op.strategy, StrategySpec::Face { .. }) {
        face_form(ui, d, m, op, picks);
        return None;
    }
    let uses = op.strategy.uses();
    let drilling = uses.holes.is_some();
    let cut_selection = op.cuts_selection();
    if uses.outline {
        outline_form(ui, d, op);
        ui.add_space(theme::SPACE_3);
    }
    if let Some(what) = what_to_pick(&op.strategy) {
        hint(ui, what);
        ui.add_space(theme::SPACE_3);
    }
    // A project's or a morph's picks are its curves, so its boundary is not
    // picked.
    if uses.boundary {
        boundary_form(
            ui,
            d,
            m,
            (&mut op.boundary, uses.curves.is_none()),
            diameter,
        );
        ui.add_space(theme::SPACE_3);
        if slopes_form(ui, d, m, &mut op.strategy) {
            ui.add_space(theme::SPACE_3);
        }
        if rest_form(ui, d, m, op) {
            ui.add_space(theme::SPACE_3);
        }
    }
    if let StrategySpec::Trace { compensation, .. } = &mut op.strategy {
        form(ui, "side", |ui| compensation_row(ui, d, compensation));
        ui.add_space(theme::SPACE_3);
    }
    if op.cuts_selection() {
        // A bore's and a circular's round walls are picked as faces; a trace's
        // curves as edges.
        let kinds: &[Kind] = if uses.holes == Some(Holes::Walls) {
            &[Kind::Face]
        } else if uses.curves == Some(Curves::Traced) {
            &[Kind::Edge]
        } else {
            &[Kind::Face, Kind::Edge]
        };
        // Its outline or boundary set to what is picked just now, with nothing
        // picked: picking starts at once when it is chosen, rather than
        // waiting for the card's button to be found.
        if !cut_selection
            && op.selection.faces.is_empty()
            && op.selection.edges.is_empty()
            && let Some(&kind) = kinds.first()
        {
            actions.push(PropAction::Arm(slot_of(kind, uses.curves, setup, index)));
        }
        pick_cards(
            ui,
            (setup, index),
            (kinds, uses.curves),
            &mut op.selection,
            picks,
            actions,
        );
    }
    if !drilling && (uses.curves.is_none() || uses.boundary) {
        drawn_boundary(ui, op, diameter, picks);
    }
    if !uses.surfaces {
        return None;
    }
    surfaces::surfaces(ui, (d, &mut op.surfaces), m, (setup, index), picks, actions)
}

/// The slopes a finish keeps to, where `strategy` has them: whether it does.
fn slopes_form(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    strategy: &mut StrategySpec,
) -> bool {
    let (StrategySpec::Scallop {
        slope_from,
        slope_to,
        ..
    }
    | StrategySpec::Contour {
        slope_from,
        slope_to,
        ..
    }
    | StrategySpec::Ramp {
        slope_from,
        slope_to,
        ..
    }
    | StrategySpec::Project {
        slope_from,
        slope_to,
        ..
    }
    | StrategySpec::Morph {
        slope_from,
        slope_to,
        ..
    }
    | StrategySpec::Spiral {
        slope_from,
        slope_to,
        ..
    }
    | StrategySpec::Radial {
        slope_from,
        slope_to,
        ..
    }
    | StrategySpec::MorphedSpiral {
        slope_from,
        slope_to,
        ..
    }) = strategy
    else {
        return false;
    };
    form(ui, "slopes", |ui| slopes(ui, d, m, slope_from, slope_to));
    true
}

/// The range of slopes a finishing pass keeps to: from at least level to
/// less than the end, which is at most upright, as the job's check has
/// them. Each is held to the other as it is typed, and one typed past the
/// other is refused with why.
fn slopes(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    slope_from: &mut f64,
    slope_to: &mut f64,
) {
    let (from, to) = (*slope_from, *slope_to);
    d.row(ui, &geo::SLOPES, "slope_from,slope_to", |ui| {
        field::narrow(ui, |ui| {
            ui.add(
                m.entry(slope_from, &entries::SLOPE_FROM)
                    .less_than(to)
                    .prefix("from")
                    .setting("slope_from"),
            );
            ui.add(
                m.entry(slope_to, &entries::SLOPE_TO)
                    .more_than(from)
                    .prefix("to")
                    .setting("slope_to"),
            );
        });
    });
}

/// Which side of its curve a trace's tool runs on.
fn compensation_row(ui: &mut egui::Ui, d: &mut Form<Operation>, compensation: &mut Compensation) {
    d.row(ui, &geo::COMPENSATION, "compensation", |ui| {
        choice::segmented(
            ui,
            compensation,
            &[
                (Compensation::Center, "on the curve"),
                (Compensation::Left, "left"),
                (Compensation::Right, "right"),
            ],
        );
    });
}

/// What the view draws for an operation's boundary or outline, and what that
/// is, under it; or that it waits for the part's silhouette, or why it cannot
/// be drawn.
fn drawn_boundary(ui: &mut egui::Ui, op: &Operation, diameter: Option<f64>, picks: ViewPicks<'_>) {
    let flat = op.strategy.uses().outline;
    if picks.shown.is_some_and(|s| s.waiting) {
        hint(
            ui,
            "Working out the part's silhouette. The boundary is drawn when it is ready.",
        );
        return;
    }
    match picks.shown.and_then(|s| s.boundary.as_ref()) {
        Some(Err(why)) => {
            error(ui, why);
        }
        Some(Ok(())) if flat => {
            let pocket = matches!(
                op.strategy,
                StrategySpec::Pocket { .. } | StrategySpec::Adaptive2d { .. }
            );
            let outline = if pocket { "The pocket" } else { "The contour" };
            let mut items = vec![(Swatch::Bold(theme::BOUNDARY), outline)];
            if diameter.is_some() {
                items.push((
                    Swatch::Hatch(theme::CHANNEL),
                    if pocket {
                        "What the tool clears"
                    } else {
                        "What the tool cuts away"
                    },
                ));
            }
            legend(ui, &items);
            hint(
                ui,
                if diameter.is_none() {
                    "Select a tool to see what it cuts."
                } else if op.outline == Outline::Selection {
                    "Both are drawn at the height of what is picked."
                } else {
                    "Both are drawn at the stock's top."
                },
            );
        }
        Some(Ok(())) => {
            let mut items = vec![
                (Swatch::Bold(theme::BOUNDARY), "The boundary"),
                (
                    Swatch::Thin(theme::BOUNDARY_LIMIT),
                    "Where the tool's center may go",
                ),
            ];
            if diameter.is_some() {
                items.push((
                    Swatch::Hatch(theme::CHANNEL),
                    "What is cut outside the part",
                ));
            }
            legend(ui, &items);
            hint(ui, boundary_hint(&op.boundary));
        }
        None => {}
    }
}

/// What to pick for a strategy whose picks are what it cuts, its holes or what
/// it runs along, rather than an area: `None` for one that cuts an area.
fn what_to_pick(strategy: &StrategySpec) -> Option<&'static str> {
    if matches!(strategy, StrategySpec::Project { .. }) {
        return Some(
            "Pick the edges to follow, open or closed. Each edge is seen from above and \
             dropped onto the part, and the tool runs along it where it rests, inside the \
             boundary. Edges joined end to end are followed as one.",
        );
    }
    if matches!(strategy, StrategySpec::Morph { .. }) {
        return Some(
            "Pick the two curves to morph between, both open or both closed. The passes \
             change shape from one curve into the other, a stepover apart, each dropped \
             onto the part inside the boundary. Edges joined end to end are one curve.",
        );
    }
    if matches!(strategy, StrategySpec::Thread { .. }) {
        return Some(
            "Pick the round wall of each hole to thread, after it is bored to size. Each \
             hole is threaded from its bottom to its top. Only holes with straight walls \
             are threaded. Bosses are not threaded yet.",
        );
    }
    let uses = strategy.uses();
    Some(match (uses.holes, uses.curves) {
        (Some(Holes::Walls), _) => {
            "Pick the round wall of each hole or boss. Each is cut from its top down to \
             its bottom, from inside a hole and round the outside of a boss. Only straight \
             walls are cut."
        }
        (Some(Holes::Rims), _) => {
            "Pick the round edge at the top of each hole. Each hole is drilled down to its \
             bottom, where its wall ends. To drill down to its bottom edge instead, pick \
             that edge too."
        }
        (None, Some(Curves::Slots)) => {
            "Pick the edges round each slot's floor, or the floor itself. Each slot is cut \
             along its middle from the Top down to the floor. A slot has two straight sides \
             and round ends, and the tool can be no wider than the slot."
        }
        (None, Some(Curves::Traced)) => {
            "Pick the edges to follow, open or closed. The tool follows each edge at its \
             height, either on it or its radius beside it. Edges joined end to end are \
             followed as one."
        }
        (None, Some(Curves::Chamfered)) => {
            "Pick the edges to chamfer, or faces to chamfer all of their edges. An edge can \
             be sharp, or the lower edge of a chamfer the model has. A click takes the loop \
             an edge goes round, or the edges running on from it."
        }
        (None, Some(Curves::Engraved)) => {
            "Pick the rim of each shape to engrave, and of any island in it, or its floor. \
             The V follows the shape's middle, as deep as its sides touch the walls. A \
             shape less deep than the V reaches is cut into."
        }
        (None, None) => return None,
    })
}

/// How something in the view is drawn, for its legend.
#[derive(Debug, Clone, Copy)]
pub(super) enum Swatch {
    /// A wide line.
    Bold([u8; 3]),
    /// A thin one.
    Thin([u8; 3]),
    /// Hatching.
    Hatch([u8; 3]),
    /// A tint over the part's faces.
    Tint([u8; 3]),
}

/// What is drawn in the view: each one's look, and its name.
pub(super) fn legend(ui: &mut egui::Ui, items: &[(Swatch, &str)]) {
    for &(swatch, name) in items {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(28.0, 14.0), egui::Sense::hover());
            let painter = ui.painter();
            let (y, x0, x1) = (rect.center().y, rect.left() + 2.0, rect.right() - 2.0);
            match swatch {
                Swatch::Tint(c) => {
                    let r = rect.shrink2(egui::vec2(2.0, 1.0));
                    let color = theme::egui_color(c);
                    painter.rect_filled(r, 0.0, color.gamma_multiply(0.5));
                    painter.rect_stroke(
                        r,
                        0.0,
                        egui::Stroke::new(1.0, color),
                        egui::StrokeKind::Inside,
                    );
                }
                Swatch::Bold(c) => {
                    let stroke = egui::Stroke::new(3.0, theme::egui_color(c));
                    painter.line_segment([egui::pos2(x0, y), egui::pos2(x1, y)], stroke);
                }
                Swatch::Thin(c) => {
                    let stroke = egui::Stroke::new(1.0, theme::egui_color(c));
                    painter.line_segment([egui::pos2(x0, y), egui::pos2(x1, y)], stroke);
                }
                Swatch::Hatch(c) => {
                    let stroke = egui::Stroke::new(1.0, theme::egui_color(c));
                    let r = rect.shrink2(egui::vec2(2.0, 1.0));
                    let mut x = r.left() - r.height();
                    while x < r.right() {
                        let a = egui::pos2(x.max(r.left()), r.bottom() - (x.max(r.left()) - x));
                        let right = (x + r.height()).min(r.right());
                        let b = egui::pos2(right, r.bottom() - (right - x));
                        painter.line_segment([a, b], stroke);
                        x += 4.0;
                    }
                }
            }
            ui.label(name);
        });
    }
    ui.add_space(theme::SPACE_2);
}

/// What a 2D operation cuts, its outline: the part's silhouette or picks, and a
/// profile's side of it: what is picked is what is cut, rather than a fence
/// for the tool. The tool's centre goes its radius and the
/// stock to leave beside it, so there is no containment or additional offset.
fn outline_form(ui: &mut egui::Ui, d: &mut Form<Operation>, op: &mut Operation) {
    let pocket = matches!(
        op.strategy,
        StrategySpec::Pocket { .. } | StrategySpec::Adaptive2d { .. }
    );
    form(ui, "outline", |ui| {
        d.row(
            ui,
            if pocket { &geo::POCKET } else { &geo::CONTOUR },
            "outline",
            |ui| {
                choice::select(
                    ui,
                    "outline",
                    &mut op.outline,
                    &[Outline::Silhouette, Outline::Selection],
                    |o| match o {
                        Outline::Silhouette => "the part's silhouette",
                        Outline::Selection => "picked faces and edges",
                    },
                );
            },
        );
        if let StrategySpec::Profile { side, .. } = &mut op.strategy {
            d.row(ui, &geo::SIDE, "side", |ui| {
                choice::select(
                    ui,
                    "side",
                    side,
                    &[ProfileSide::Outside, ProfileSide::Inside, ProfileSide::On],
                    |s| match s {
                        ProfileSide::Outside => "outside the contour",
                        ProfileSide::Inside => "inside the contour",
                        ProfileSide::On => "on the contour",
                    },
                );
            });
        }
    });
    // The side is the area's, not each loop's: a part's holes are cut from
    // inside them, a hole's islands from outside them.
    if let StrategySpec::Profile { side, .. } = op.strategy {
        hint(
            ui,
            match side {
                ProfileSide::Outside => {
                    "Cuts a part out. The tool runs round outside the contour, and \
                     inside any hole in it."
                }
                ProfileSide::Inside => {
                    "Cuts a hole out. The tool runs round inside the contour, and \
                     outside anything left standing in it."
                }
                ProfileSide::On => "Cuts a groove. The tool's center runs on the contour.",
            },
        );
    }
}

/// What facing faces: the stock's footprint, and how far past it. It has nothing to pick.
fn face_form(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    op: &mut Operation,
    picks: ViewPicks<'_>,
) {
    if let StrategySpec::Face {
        stock_offset,
        padding_left,
        padding_right,
        padding_front,
        padding_back,
        ..
    } = &mut op.strategy
    {
        form(ui, "face", |ui| {
            d.row(ui, &geo::STOCK_OFFSET, "stock_offset", |ui| {
                ui.add(m.entry(stock_offset, &entries::STOCK_OFFSET));
            });
            for (topic, entry, value) in [
                (&geo::PADDING_LEFT, &entries::PADDING_LEFT, padding_left),
                (&geo::PADDING_RIGHT, &entries::PADDING_RIGHT, padding_right),
                (&geo::PADDING_FRONT, &entries::PADDING_FRONT, padding_front),
                (&geo::PADDING_BACK, &entries::PADDING_BACK, padding_back),
            ] {
                d.row(ui, topic, entry.path, |ui| {
                    ui.add(m.entry(value, entry));
                });
            }
        });
    }
    ui.add_space(theme::SPACE_3);
    match picks.shown.and_then(|s| s.boundary.as_ref()) {
        Some(Err(why)) => {
            error(ui, why);
        }
        Some(Ok(())) => legend(ui, &[(Swatch::Bold(theme::BOUNDARY), "What is faced")]),
        None => {}
    }
    hint(
        ui,
        "Faces the stock's top flat, down to the Bottom height. The tool reaches one \
         radius past the faced area, and every pass runs off the stock.",
    );
}

/// Rest machining, on the Geometry tab, for a strategy that has
/// it: ticked to clear only what the operations before left, then how thin a
/// skin of it is let be. Whether it was shown.
fn rest_form(ui: &mut egui::Ui, d: &mut Form<Operation>, m: Measure, op: &mut Operation) -> bool {
    let StrategySpec::Adaptive {
        rest_machining,
        ignore_stock_less_than,
        ..
    } = &mut op.strategy
    else {
        return false;
    };
    ui.horizontal(|ui| {
        typed::named("rest_machining", || {
            choice::toggle(ui, rest_machining, "Rest machining: only what was left")
        })
        .help(&geo::REST_MACHINING);
        d.reset(ui, "rest_machining");
    });
    if *rest_machining {
        ui.add_space(theme::SPACE_2);
        widgets::sub_form(ui, "rest", |ui| {
            d.row(ui, &geo::IGNORE_LESS_THAN, "ignore_stock_less_than", |ui| {
                ui.add(m.entry(ignore_stock_less_than, &entries::IGNORE_STOCK_LESS_THAN));
            });
        });
        hint(
            ui,
            "What the operations above this one cut away is no longer stock, so this \
             operation is generated after them.",
        );
    }
    true
}

/// The machining boundary, where the tool may go against it, and how far past
/// it. Picks are offered as the boundary only where
/// `picked`.
fn boundary_form(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (g, picked): (&mut MachiningBoundary, bool),
    diameter: Option<f64>,
) {
    let before = (g.kind, g.containment);
    let kinds: &[Boundary] = if picked {
        &[
            Boundary::Stock,
            Boundary::BoundingBox,
            Boundary::Silhouette,
            Boundary::Selection,
        ]
    } else {
        &[Boundary::Stock, Boundary::BoundingBox, Boundary::Silhouette]
    };
    form(ui, "geometry", |ui| {
        d.row(ui, &geo::BOUNDARY, "boundary.kind", |ui| {
            choice::select(ui, "boundary", &mut g.kind, kinds, |b| match b {
                Boundary::Stock => "the stock",
                Boundary::BoundingBox => "the part's bounding box",
                Boundary::Silhouette => "the part's silhouette",
                Boundary::Selection => "picked faces and edges",
            });
        });
        if g.kind != Boundary::Stock {
            d.row(ui, &geo::CONTAINMENT, "boundary.containment", |ui| {
                choice::select(
                    ui,
                    "containment",
                    &mut g.containment,
                    &[
                        Containment::Center,
                        Containment::Inside,
                        Containment::Outside,
                    ],
                    |c| match c {
                        Containment::Center => "center on boundary",
                        Containment::Inside => "inside boundary",
                        Containment::Outside => "outside boundary",
                    },
                );
            });
        }
        d.row(ui, &geo::ADDITIONAL_OFFSET, "boundary.margin", |ui| {
            ui.add(m.entry(&mut g.margin, &entries::MARGIN));
        });
    });
    // Chosen just now, a boundary with no room round the part is given it, as a
    // new operation's is: set once, as a number, so changing the tool later
    // does not move it.
    if (g.kind, g.containment) != before
        && g.needs_room()
        && let Some(d) = diameter
    {
        g.margin = d;
    }
}

/// What the view shows for an operation's boundary.
fn boundary_hint(g: &MachiningBoundary) -> &'static str {
    if g.needs_room() {
        "The tool only touches the part's walls, so nothing outside them is cut. An \
         additional offset makes room for a channel round the part."
    } else {
        "The view shows, at the stock's top, the boundary where the tool's center may go, \
         and hatched, what is cut outside the part."
    }
}

/// What a click in the view fills when picks of `kind` are wanted for
/// operation `op` of `setup`, whose picks are `curves` where they are curves.
fn slot_of(kind: Kind, curves: Option<Curves>, setup: &str, op: usize) -> Slot {
    let setup = setup.to_string();
    match (kind, curves) {
        (Kind::Face, _) => Slot::Faces { setup, op },
        // A trace's edges run on along smooth joints, open or closed.
        (Kind::Edge, Some(Curves::Traced)) => Slot::Curves { setup, op },
        // A chamfer's, round their loop, or along their chain where they
        // close none.
        (Kind::Edge, Some(Curves::Chamfered)) => Slot::Chains { setup, op },
        (Kind::Edge, _) => Slot::Edges { setup, op },
    }
}

/// The cards of picked faces and edges, each with a way to pick more in the view.
fn pick_cards(
    ui: &mut egui::Ui,
    (setup, index): (&str, usize),
    (kinds, curves): (&[Kind], Option<Curves>),
    selection: &mut camcraft_job::Selection,
    picks: ViewPicks<'_>,
    actions: &mut Vec<PropAction>,
) {
    for &kind in kinds {
        let topic = match (kind, curves) {
            (Kind::Face, Some(Curves::Chamfered)) => &geo::CHAMFER_FACES,
            (Kind::Face, Some(Curves::Engraved)) => &geo::ENGRAVE_FACES,
            (Kind::Face, _) => &geo::FACES,
            (Kind::Edge, Some(Curves::Traced)) => &geo::CURVES,
            (Kind::Edge, Some(Curves::Chamfered)) => &geo::CHAMFER_EDGES,
            (Kind::Edge, Some(Curves::Engraved)) => &geo::ENGRAVE_EDGES,
            (Kind::Edge, _) => &geo::EDGES,
        };
        let slot = slot_of(kind, curves, setup, index);
        let list = match kind {
            Kind::Face => &mut selection.faces,
            Kind::Edge => &mut selection.edges,
        };
        // A row for each face, and for each loop of edges.
        let rows: Vec<PickRow> = match (kind, picks.shown) {
            (Kind::Edge, Some(s)) => s
                .edge_loops
                .iter()
                .map(|(picks, what)| (picks.clone(), Some(what.clone())))
                .collect(),
            (Kind::Face, shown) => each_alone(shown.map(|s| s.faces.as_slice()), list.len()),
            (Kind::Edge, None) => each_alone(None, list.len()),
        };
        let mut clear = false;
        let mut asked = None;
        let any = !list.is_empty();
        widgets::topic_card(
            ui,
            topic,
            |ui| {
                asked = select_button(ui, &slot, picks.armed);
                if any && widgets::button(ui, Variant::Ghost, Size::Sm, None, "Clear").clicked() {
                    clear = true;
                }
            },
            |ui| {
                if list.is_empty() {
                    hint(ui, "None picked.");
                }
                pick_list(ui, PickList::Selection(kind), list, &rows, actions);
            },
        );
        actions.extend(asked);
        if clear {
            list.clear();
        }
        ui.add_space(theme::SPACE_3);
    }
}

/// The button on a card of picks that picks into `slot` in the view, or, while
/// `armed` is that slot, says it is done: what it asks for, pressed.
pub(super) fn select_button(
    ui: &mut egui::Ui,
    slot: &Slot,
    armed: Option<&Slot>,
) -> Option<PropAction> {
    if armed == Some(slot) {
        widgets::button(ui, Variant::Primary, Size::Sm, None, "Done")
            .clicked()
            .then_some(PropAction::Disarm)
    } else {
        widgets::button(
            ui,
            Variant::Ghost,
            Size::Sm,
            Some(Icon::MousePointerClick),
            "Select in view…",
        )
        .clicked()
        .then(|| PropAction::Arm(slot.clone()))
    }
}

/// A row of a list of picks: the places in the job's list of the picks it stands
/// for, and what they are or why they cannot be found, once the view has looked.
pub(super) type PickRow = (Vec<usize>, Option<Result<String, String>>);

/// A row for each of `count` picks alone: with what each is, or why it cannot
/// be found, from `found` once the view has looked; as the job names it until
/// then.
pub(super) fn each_alone(found: Option<&[Result<String, String>]>, count: usize) -> Vec<PickRow> {
    match found {
        Some(found) => found
            .iter()
            .enumerate()
            .map(|(i, f)| (vec![i], Some(f.clone())))
            .collect(),
        None => (0..count).map(|i| (vec![i], None)).collect(),
    }
}

/// `list`, the operation's picks it is as `which` says, as the engine finds
/// them, a row for each of `rows`: the picks it stands for, and what they are
/// or why they cannot be found, cut short with all of it on hover where it is
/// too long for the row. Each row can be taken out, and a row under the
/// pointer shows its picks in the view.
pub(super) fn pick_list(
    ui: &mut egui::Ui,
    which: PickList,
    list: &mut Vec<FeatureRef>,
    rows: &[PickRow],
    actions: &mut Vec<PropAction>,
) {
    let mut remove = None;
    for (picks, found) in rows {
        let Some((&i, r)) = picks.first().and_then(|i| Some((i, list.get(*i)?))) else {
            continue;
        };
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::CONTROL_SM),
            egui::Sense::hover(),
        );
        let hovered = ui.rect_contains_pointer(rect);
        list_row_background(ui, rect, false, hovered);
        if hovered {
            actions.push(PropAction::HoverRow(which, i));
        }
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(egui::vec2(theme::SPACE_3, 0.0)))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        // The button first, so what the row says is cut short beside it.
        if hovered && widgets::icon_button(&mut row, Icon::X, "take it out").clicked() {
            remove = Some(picks);
        }
        let text = match found {
            Some(Ok(what)) => egui::RichText::new(what),
            Some(Err(why)) => widgets::error_text(why),
            None => widgets::hint_text(format!("{} on '{}'", r.index, r.model)),
        };
        row.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(text).truncate());
        });
    }
    if let Some(picks) = remove {
        let mut i = 0;
        list.retain(|_| {
            i += 1;
            !picks.contains(&(i - 1))
        });
    }
}
