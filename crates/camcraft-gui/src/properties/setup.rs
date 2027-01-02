//! A setup's panel: which of its layouts' parts it machines (Models), what
//! is on the table with them (Fixtures: in [`fixtures`]), and where it stands
//! each layout, which way up, and where zero is (Position). Its stocks are its
//! layouts' ([decision 0091]). What a machine is told of it is its program's
//! ([decision 0075]): a line says which write it, each a way to it.
//!
//! [decision 0075]: ../../../../docs/decisions/0075-nc-programs.md
//! [decision 0091]: ../../../../docs/decisions/0091-layouts.md

use camcraft_job::limits::model as limits;
use camcraft_job::orientation::{Axis, Orientation};
use camcraft_job::quantity::Quantity;
use camcraft_job::{LayoutPlace, LengthUnit, Locate, PIN_SIZES, Pins, Setup};
use eframe::egui;

use super::parts::{Names, names_with, row};
use super::{PropAction, ViewPicks, cannot_generate, fixtures, header, work_zero};
use crate::document::{Document, ModelSlot, Selection};
use crate::picking::slots::Slot;
use camcraft_ui::field::{self, choice};
use camcraft_ui::form::Form;
use camcraft_ui::help::topics::setup as topics;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Icon, Size, Tab, Variant, form, hint};

/// Which tab a setup shows: the same for every setup, so moving between them
/// keeps the place.
const TAB: &str = "setup-tab";

/// The setup's tabs, by their place: what it machines and from what, what
/// is on the table with it, and where each layout stands and where zero is.
const PARTS: usize = 0;
const FIXTURES: usize = 1;
const POSITION: usize = 2;

/// What the Fixtures tab says first.
const FIXTURES_ARE: &str = "Fixtures are the clamps, screws, vises and jigs on the table during this \
                            setup. camcraft keeps the tool clear of them and fails a program that \
                            would hit one.";

/// Why a place cannot be copied yet.
const WAIT: &str = "waits until its models have loaded, to place the copy clear of the others";

/// What a place's card asks for, done once the form is put back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlaceAsk {
    /// Another place, a copy of the last, clear of the rest.
    Add,
    /// A copy of this place, clear of the rest.
    Duplicate(usize),
    /// This place gone.
    Remove(usize),
}

/// Where setup `name` stands on the machine it is shown for, and on the one
/// its dot in the tree is for where that is another, and its Checks button
/// beside it, lit while the checks are open: what they found, at each move.
fn standing(
    ui: &mut egui::Ui,
    doc: &Document,
    name: &str,
    checks_open: bool,
    actions: &mut Vec<PropAction>,
) {
    let mut said = crate::browser::status_text(doc.status(name)).to_string();
    let (machine, worst) = doc.worst(name);
    if let Some(machine) = machine.filter(|_| worst != doc.status(name)) {
        said = format!(
            "{said}. On {machine}: {}",
            crate::browser::status_text(worst)
        );
    }
    // The button first, at the right: the words wrap in the room it leaves.
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
        if super::window_button(ui, checks_open, "Checks", "what its checks found") {
            actions.push(PropAction::ToggleChecks);
        }
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
            ui.add(egui::Label::new(widgets::hint_text(said)).wrap());
        });
    });
    ui.add_space(theme::SPACE_3);
}

/// Setup `name`'s panel, on its Fixtures tab where fixture `chosen` is
/// selected. The fixture its Fixtures tab lights in the view, if any
/// ([`fixtures::show`]). `checks_open` lights its Checks button.
pub(super) fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    m: Measure,
    (name, chosen): (&str, Option<&str>),
    (picks, checks_open): (ViewPicks<'_>, bool),
    actions: &mut Vec<PropAction>,
) -> Option<String> {
    if doc.setup(name).is_none() {
        doc.select(Selection::Setups);
        return None;
    }
    let id = ui.id().with(("setup", name));
    // Where the panel is drawn and what of it is in sight, for the pictures'
    // checks that nothing in it lies over another.
    ui.data_mut(|d| {
        d.insert_temp(egui::Id::new("setup-panel-ui"), ui.unique_id());
        d.insert_temp(egui::Id::new("setup-panel-rect"), ui.clip_rect());
    });
    if header(ui, "Setup", id, name, (doc, Selection::Setup(name.into()))) {
        return None;
    }
    standing(ui, doc, name, checks_open, actions);
    cannot_generate(ui, doc, name);
    written_by(ui, doc, name);

    // Picking in the view needs the setup laid out: a layout with a part and
    // a stock to lay out.
    let ready = doc.setups.get(name).and_then(|s| s.ready.as_ref());
    let laid_out = ready.is_some_and(|l| l.prepared.is_ok());
    // Its places' blocks overlap: said under them, where they are moved.
    let overlap = ready
        .filter(|l| l.overlap)
        .and_then(|l| l.prepared.as_ref().err().cloned());
    let why_not = (!laid_out).then_some("give the setup's layout a model and a stock first");
    let layout_names: Vec<String> = doc.job.layouts.iter().map(|l| l.name.clone()).collect();
    // Its layouts' parts, at any place, and those it machines.
    let part_names = doc.setup_parts(name);
    let machined = doc.setup_machined(name);
    let held = doc
        .setup(name)
        .map(|s| doc.job.layouts_of(s))
        .unwrap_or_default();
    let stock_names: Vec<(String, Vec<String>)> = held
        .iter()
        .map(|l| {
            let stocks = l.stocks.iter().map(|x| x.name.clone()).collect();
            (l.name.clone(), stocks)
        })
        .collect();
    // A place is copied clear of the others once its blocks can be
    // measured: once every part it stands is loaded and placed.
    let measurable = held.iter().all(|l| {
        l.parts
            .iter()
            .enumerate()
            .all(|(i, p)| matches!(doc.part_slot(&l.name, i, p), Some(ModelSlot::Ready(..))))
    });
    let start_refused = doc
        .setup_index(name)
        .and_then(|i| doc.job.check_starts(i).err())
        .map(|e| e.to_string());
    let origin_lost = picks
        .shown
        .and_then(|s| s.origin.as_ref())
        .is_some_and(Result::is_err);
    // What each setting shows as changed from, and goes back to.
    let def = doc.setup_defaults(name)?;
    let of = camcraft_job::ExpressionOf::Setup(name.to_string());
    let formulas = doc
        .setup(name)
        .map(|s| camcraft_ui::formulas::of(&doc.job, doc.faults_of(&of), s, None, m))?;
    // How it is located, where it starts from another setup, and what of
    // that the job refuses or the layout finds no room for.
    let pinned = pinned(doc, name, ready.and_then(|l| l.prepared.as_ref().ok()), m);
    let on_pins = doc
        .setup_index(name)
        .and_then(|i| work_zero::OnPins::of(&doc.job, i));
    let unit = doc.job.unit;
    // The setups it may start from: those the job would take.
    let offered = doc.starts_offered(name);
    let s = doc.setup_mut(name)?;
    let layouts_before: Vec<String> = s.places.iter().map(|p| p.layout.clone()).collect();
    let mut d = Form::of(&*s, &def).formulas(formulas);
    let mut asked = None;

    // Which layout it cuts, above its tabs, where it is looked for first.
    cuts(ui, &mut d, &mut s.places, &layout_names);

    let tabs = [
        Tab::new("Models")
            .count(machined.len())
            .flagged(machined.is_empty() || stock_names.iter().all(|(_, s)| s.is_empty())),
        Tab::new("Fixtures").count(s.fixtures.len()),
        Tab::new("Position")
            .count(s.places.len())
            .flagged(origin_lost || overlap.is_some()),
    ];
    let picking = match picks.armed {
        Some(Slot::Models { .. }) => Some(PARTS),
        Some(Slot::PlaceFixture { .. }) => Some(FIXTURES),
        Some(Slot::WorkZero { .. }) => Some(POSITION),
        _ => None,
    };
    // A fixture selected in the tree shows on its tab.
    let wanted = picking.or(chosen.map(|_| FIXTURES));
    let page = widgets::remembered_tabs(ui, egui::Id::new(TAB), &tabs, 0, wanted);
    // Another tab chosen while picking stops it: what is picked is out of
    // sight. A fixture selected goes out of sight too, and the setup is
    // what is selected then.
    if picking.is_some_and(|p| p != page) {
        actions.push(PropAction::Disarm);
    }
    let unchosen = chosen.is_some() && page != FIXTURES;
    // Drawn once the setup's own settings are put back: they edit the job
    // through the document.
    let mut fixtures_shown = false;
    match page {
        PARTS => {
            let mut list = machined.clone();
            let last = machined.len() == 1;
            names_with(
                ui,
                &Names {
                    id: id.with("models"),
                    title: "Models machined",
                    topic: None,
                    all: &part_names,
                    empty: "Its layouts have no models yet. Add some to machine them.",
                    pick: Some((
                        Slot::Models {
                            setup: name.to_string(),
                        },
                        why_not,
                    )),
                    more: Some((
                        "Add model files…",
                        PropAction::AddModels(crate::document::ModelsFor::Setup(name.to_string())),
                    )),
                    withheld: None,
                },
                &mut list,
                picks,
                actions,
                // The last it machines stays: machining none would machine
                // them all.
                |ui, _, part| row(ui, part, !part_names.iter().any(|x| x == part), !last),
            );
            if list != machined && !list.is_empty() {
                // Taken out, its picks go with it, as removing it from the
                // job takes them: the setup could not read them, and would
                // not run.
                for gone in machined.iter().filter(|m| !list.contains(m)) {
                    s.take_model_out(gone);
                }
                // Every part, where it named none, names none still.
                let every = part_names.iter().all(|p| list.contains(p));
                if !(s.models.is_empty() && every) {
                    s.models = list;
                }
            }
            if s.places.len() > 1 {
                ui.add_space(theme::SPACE_2);
                hint(
                    ui,
                    "These models are cut at every place on the bed whose layout has them. \
                     The places are set under Position.",
                );
            }
            if let Some(text) = cut_from(&stock_names) {
                ui.add_space(theme::SPACE_3);
                hint(ui, &text);
            }
            ui.add_space(theme::SPACE_4);
            form(ui, "starts-from", |ui| {
                d.row(ui, &topics::STARTS_FROM, "starts_from", |ui| {
                    starts_from(ui, &mut s.starts_from, &offered);
                });
            });
            if let Some(why) = &start_refused {
                ui.add_space(theme::SPACE_2);
                widgets::diagnostic(ui, widgets::Level::Err, why, |_| {});
            } else if let Some(from) = &s.starts_from {
                ui.add_space(theme::SPACE_2);
                hint(
                    ui,
                    &format!(
                        "It is simulated, checked and played back from what '{from}' left of each \
                         block, and it is generated after that setup."
                    ),
                );
            }
            ui.add_space(theme::SPACE_4);
            form(ui, "group-by-tool", |ui| {
                d.row(ui, &topics::GROUP_BY_TOOL, "group_by_tool", |ui| {
                    choice::toggle(ui, &mut s.group_by_tool, "where the order does not matter");
                });
            });
            if s.group_by_tool {
                ui.add_space(theme::SPACE_2);
                hint(
                    ui,
                    "The tree lists the operations in the order they are cut once the setup is \
                     generated. An operation keeps its place after one whose stock it reads or \
                     that cuts where it cuts.",
                );
            }
        }
        FIXTURES => {
            fixtures_shown = true;
            hint(ui, FIXTURES_ARE);
            ui.add_space(theme::SPACE_3);
            form(ui, "held-from-below", |ui| {
                d.row(ui, &topics::HELD_FROM_BELOW, "held_from_below", |ui| {
                    choice::toggle(
                        ui,
                        &mut s.held_from_below,
                        "vacuum, tape, glue or screws hold the stock down",
                    );
                });
            });
            ui.add_space(theme::SPACE_3);
        }
        _ => {
            places(
                ui,
                (&mut d, m),
                &mut s.places,
                (&layout_names, measurable),
                &mut asked,
            );
            if let Some(why) = &overlap {
                ui.add_space(theme::SPACE_2);
                widgets::diagnostic(ui, widgets::Level::Err, why, |_| {});
            }
            if s.starts_from.is_some() {
                ui.add_space(theme::SPACE_4);
                form(ui, "locate", |ui| {
                    locate(ui, &mut d, m, &mut s.locate, unit);
                });
                if let Some((level, said)) = &pinned {
                    ui.add_space(theme::SPACE_2);
                    match level {
                        Some(level) => {
                            widgets::diagnostic(ui, *level, said, |_| {});
                        }
                        None => {
                            hint(ui, said);
                        }
                    }
                }
            }
            ui.add_space(theme::SPACE_4);
            work_zero::show(
                ui,
                &mut d,
                m,
                (name, on_pins.as_ref()),
                &mut s.origin,
                picks,
                actions,
            );
        }
    }
    d.apply(s);
    let layouts_now: Vec<String> = s.places.iter().map(|p| p.layout.clone()).collect();
    match asked {
        Some(PlaceAsk::Add) => {
            doc.add_place(name);
        }
        Some(PlaceAsk::Duplicate(k)) => {
            doc.duplicate_place(name, k);
        }
        Some(PlaceAsk::Remove(k)) => {
            doc.remove_place(name, k);
        }
        None if layouts_now != layouts_before => doc.keep_to_places(name),
        None => {}
    }
    if unchosen {
        doc.select(Selection::Setup(name.to_string()));
    }
    if !fixtures_shown {
        return None;
    }
    fixtures::show(ui, doc, m, (name, chosen), (picks, why_not), actions)
}

/// How setup `name` of `doc` is located, as its Position tab says it under
/// Locate by, laid out as `prepared` where it is: on pins, where they are
/// and what bores them, or why it cannot be; `None` by the edges, which
/// says nothing. A level where it is a fault to show as one.
fn pinned(
    doc: &Document,
    name: &str,
    prepared: Option<&std::sync::Arc<camcraft_engine::setup::Prepared>>,
    m: Measure,
) -> Option<(Option<widgets::Level>, String)> {
    let index = doc.setup_index(name)?;
    let setup = doc.job.setups.get(index)?;
    let pins = setup.locate.pins()?;
    let refused = doc
        .job
        .check_locate(index)
        .and_then(|()| match doc.job.pinned_from(index) {
            Some(from) => doc.job.check_locate(from),
            None => Ok(()),
        });
    if let Err(e) = refused {
        return Some((Some(widgets::Level::Err), e.to_string()));
    }
    let from = setup.starts_from.as_deref()?;
    let op = doc
        .job
        .pinned_from(index)
        .and_then(|f| Some((f, doc.job.pin_holes_of(f)?.0)))
        .and_then(|(f, i)| doc.job.setups.get(f)?.operations.get(i))
        .map_or("its first operation", |o| o.name.as_str());
    if let Some(no) = prepared
        .and_then(|p| p.pins.as_ref())
        .and_then(|p| p.holes.as_ref().err())
    {
        return Some((
            Some(widgets::Level::Warn),
            format!(
                "There is no room for the holes on the line the block turns about: they must be \
                 {} apart and keep clear of every model. Make the stock longer along that line, \
                 or choose a smaller pin.",
                m.length(no.apart, 1)
            ),
        ));
    }
    Some((
        None,
        format!(
            "'{from}' bores two holes {} across through the block and into the spoilboard, in its \
             operation '{op}', on the line the block turns about. Put a pin in each hole, then \
             turn the block over onto them. This setup's X and Y zero follow the pins: touch off \
             only its Z.",
            m.length(pins.hole(), 2)
        ),
    ))
}

/// How a setup turned over is lined up, `value`, in a job in `unit`: by the
/// edges, or on dowel pins of a size chosen from the common ones, a fit
/// and how far into the spoilboard.
fn locate(
    ui: &mut egui::Ui,
    d: &mut Form<Setup>,
    m: Measure,
    value: &mut Locate,
    unit: LengthUnit,
) {
    d.row(ui, &topics::LOCATE_BY, "locate", |ui| {
        let mut on_pins = value.pins().is_some();
        choice::segmented(ui, &mut on_pins, &[(false, "Edges"), (true, "Dowel pins")]);
        match (on_pins, &*value) {
            (true, Locate::Edges) => *value = Locate::Pins(Pins::fresh(unit)),
            (false, Locate::Pins(_)) => *value = Locate::Edges,
            _ => {}
        }
    });
    let Locate::Pins(pins) = value else {
        return;
    };
    use camcraft_job::limits::setup::{FIT, INTO_SPOILBOARD};
    d.row(ui, &topics::PIN, "locate.pin", |ui| {
        pin_choice(ui, &mut pins.pin, m, unit);
    });
    d.row(ui, &topics::FIT, "locate.fit", |ui| {
        ui.add(m.field(&mut pins.fit, Quantity::Length).within(FIT));
    });
    d.row(
        ui,
        &topics::INTO_SPOILBOARD,
        "locate.into_spoilboard",
        |ui| {
            ui.add(
                m.field(&mut pins.into_spoilboard, Quantity::Length)
                    .within(INTO_SPOILBOARD),
            );
        },
    );
}

/// A pin's diameter, `pin`, chosen among the common sizes, those of the
/// job's `unit` first, each said as it is sold and, where that is in the
/// other unit, in the job's; one a file gives that is none of them shows as
/// its length.
fn pin_choice(ui: &mut egui::Ui, pin: &mut f64, m: Measure, unit: LengthUnit) {
    let inch = |name: &str| name.ends_with(" in");
    let said = |name: &str, diameter: f64| {
        if inch(name) == (unit == LengthUnit::Inch) {
            name.to_string()
        } else {
            format!("{name} ({})", m.length(diameter, 2))
        }
    };
    let near = |d: f64| (d - *pin).abs() < 1e-6;
    let shown = PIN_SIZES
        .iter()
        .find(|p| near(p.diameter))
        .map_or_else(|| m.length(*pin, 2), |p| said(p.name, p.diameter));
    let mut sizes: Vec<_> = PIN_SIZES.iter().collect();
    sizes.sort_by_key(|p| inch(p.name) != (unit == LengthUnit::Inch));
    let mut chosen = None;
    choice::Select::new("pin-size", shown).show(ui, |list| {
        for p in sizes {
            if list.option(near(p.diameter), said(p.name, p.diameter)) {
                chosen = Some(p.diameter);
            }
        }
    });
    if let Some(d) = chosen {
        *pin = d;
    }
}

/// Which layout the setup cuts, a row of its own above its tabs ([`places`]
/// holds the same and more): holding one place, the chooser of that place's
/// card, the same setting; holding more, what they hold, *3 places: board
/// ×2, lid*, a link to Position, where each place's is chosen; holding none,
/// the chooser that stands one at its first place, as Position has.
fn cuts(ui: &mut egui::Ui, d: &mut Form<Setup>, places: &mut Vec<LayoutPlace>, layouts: &[String]) {
    let mut to_position = false;
    form(ui, "setup-cuts", |ui| {
        if places.len() > 1 {
            let text = format!(
                "{} places: {}",
                places.len(),
                crate::browser::places_text(places)
            );
            // Not a setting of its own: what the places hold, each set
            // on its card.
            widgets::row(ui, &topics::LAYOUT, |ui| {
                if ui
                    .link(text)
                    .on_hover_text("choose each place's layout under Position")
                    .clicked()
                {
                    to_position = true;
                }
            });
        } else if let Some(one) = places.first_mut() {
            d.row(ui, &topics::LAYOUT, "place.0.layout", |ui| {
                layout_choice(ui, "setup-cuts", &mut one.layout, layouts);
            });
        } else {
            let mut first = String::new();
            d.row(ui, &topics::LAYOUT, "place.0.layout", |ui| {
                layout_choice(ui, "setup-cuts", &mut first, layouts);
            });
            if !first.is_empty() {
                places.push(LayoutPlace::of(first));
            }
        }
    });
    if to_position {
        ui.data_mut(|d| d.insert_temp(egui::Id::new(TAB), POSITION));
    }
    ui.add_space(theme::SPACE_3);
}

/// What the setup cuts, said of its layouts' stocks, `stocks`, each with
/// its layout's name: "Cut from Stock 1." for one layout, whose name the
/// Layout row above says ([`cuts`]). Nothing where it holds no layout: the
/// Layout row says so.
fn cut_from(stocks: &[(String, Vec<String>)]) -> Option<String> {
    Some(match stocks {
        [] => return None,
        [(_, s)] if s.is_empty() => {
            "Its layout has no stock yet. The setup needs stock to cut.".into()
        }
        [(_, s)] => format!("Cut from {}.", s.join(", ")),
        many => {
            let each: Vec<String> = many
                .iter()
                .map(|(l, s)| match s.as_slice() {
                    [] => format!("layout '{l}' has no stock yet"),
                    s => format!("layout '{l}''s {}", s.join(", ")),
                })
                .collect();
            format!("Cut from its layouts' stocks: {}.", each.join("; "))
        }
    })
}

/// The setup's places, `places`, each a card: its layout, chosen among
/// `layouts`, which way up and where on the bed; with a way to copy or
/// remove it, never the last, and to add another. A copy is placed clear of
/// the others, so waits until they can be measured, `measurable`. What is
/// asked of them goes in `asked`. Holding none, the layout chosen is its
/// first.
fn places(
    ui: &mut egui::Ui,
    (d, m): (&mut Form<Setup>, Measure),
    places: &mut Vec<LayoutPlace>,
    (layouts, measurable): (&[String], bool),
    asked: &mut Option<PlaceAsk>,
) {
    if places.is_empty() {
        // Holding nothing yet: the layout chosen is its first place.
        hint(ui, "It cuts no layout yet. Choose the layout to cut.");
        let mut first = String::new();
        form(ui, ("place", 0), |ui| {
            d.row(ui, &topics::LAYOUT, "place.0.layout", |ui| {
                layout_choice(ui, ("place-layout", 0), &mut first, layouts);
            });
        });
        if !first.is_empty() {
            places.push(LayoutPlace::of(first));
        }
        return;
    }
    let only = places.len() == 1;
    for (k, place) in places.iter_mut().enumerate() {
        if k > 0 {
            ui.add_space(theme::SPACE_3);
        }
        let title = format!("Place {}", k + 1);
        widgets::card_helped(
            ui,
            &title,
            Some(&topics::PLACE),
            |ui| {
                let remove = ui
                    .add_enabled_ui(!only, |ui| widgets::icon_button(ui, Icon::Trash, "Delete"))
                    .inner
                    .on_disabled_hover_text(
                        "A setup needs at least one place, the spot where it cuts a layout",
                    );
                if remove.clicked() {
                    *asked = Some(PlaceAsk::Remove(k));
                }
                let copy = ui
                    .add_enabled_ui(measurable, |ui| {
                        widgets::icon_button(ui, Icon::Copy, "Duplicate")
                    })
                    .inner
                    .on_disabled_hover_text(format!("Duplicating {WAIT}"));
                if copy.clicked() {
                    *asked = Some(PlaceAsk::Duplicate(k));
                }
            },
            |ui| {
                form(ui, ("place", k), |ui| {
                    d.row(ui, &topics::LAYOUT, &format!("place.{k}.layout"), |ui| {
                        layout_choice(ui, ("place-layout", k), &mut place.layout, layouts);
                    });
                });
                ui.add_space(theme::SPACE_2);
                orientation(ui, d, k, &mut place.orientation);
                ui.add_space(theme::SPACE_2);
                form(ui, ("place-position", k), |ui| {
                    let path = format!("place.{k}.position");
                    d.row(ui, &topics::PLACE_POSITION, &path, |ui| {
                        field::narrow(ui, |ui| {
                            let axes = ["X ", "Y ", "Z "].into_iter().zip(&mut place.position);
                            for (i, (axis, v)) in axes.enumerate() {
                                ui.add(
                                    m.field(v, Quantity::Length)
                                        .within(limits::POSITION)
                                        .prefix(axis)
                                        .setting(format!("{path}.{i}")),
                                );
                            }
                        });
                    });
                });
            },
        );
    }
    ui.add_space(theme::SPACE_3);
    let add = ui
        .add_enabled_ui(measurable, |ui| {
            widgets::button(
                ui,
                Variant::Secondary,
                Size::Sm,
                Some(Icon::Plus),
                "Add place",
            )
        })
        .inner
        .on_hover_text("another of the last place's layout, the same way up, beside the others")
        .on_disabled_hover_text(format!("Adding a place {WAIT}"));
    if add.clicked() {
        *asked = Some(PlaceAsk::Add);
    }
}

/// Which machines cut setup `name`, each a link that selects it, and,
/// where it is generated for more than one machine, which it is shown as
/// generated for; or that none does, with a way to the NC programs
/// group.
fn written_by(ui: &mut egui::Ui, doc: &mut Document, name: &str) {
    let writers: Vec<String> = doc
        .job
        .machines_cutting(name)
        .map(|o| o.name.clone())
        .collect();
    let mut go = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if writers.is_empty() {
            ui.label(widgets::hint_text(
                "No machine cuts this setup yet. Add it to one under ",
            ));
            if ui.link("NC programs").clicked() {
                go = Some(Selection::Programs);
            }
            ui.label(widgets::hint_text("."));
            return;
        }
        ui.label(widgets::hint_text("Cut on "));
        for (i, w) in writers.iter().enumerate() {
            if i > 0 {
                ui.label(widgets::hint_text(", "));
            }
            if ui.link(w).on_hover_text("shows this machine").clicked() {
                go = Some(Selection::Machine(w.clone()));
            }
        }
    });
    if let Some(index) = doc.setup_index(name)
        && doc.job.machines_of(index).len() > 1
    {
        let shown = doc
            .shown_machine(index)
            .map_or_else(|| "no machine".to_string(), |m| format!("machine '{m}'"));
        hint(
            ui,
            &format!(
                "Shown as run on {shown}. It is cut on more than one machine. \
                 Choose which under the view, beside \"as run on\"."
            ),
        );
    }
    if let Some(selection) = go {
        doc.select(selection);
    }
    ui.add_space(theme::SPACE_3);
}

/// Which way place `k` stands its layout, `o`: which of the layout's faces
/// is on top, and which of its directions then runs along the machine's X.
fn orientation(ui: &mut egui::Ui, d: &mut Form<Setup>, k: usize, o: &mut Orientation) {
    let mut turned = None;
    let (z_was, flipped) = (o.z, o.flipped());
    ui.horizontal(|ui| {
        if widgets::button(ui, Variant::Ghost, Size::Sm, None, "As drawn")
            .on_hover_text("the layout's top face up, as it is drawn")
            .clicked()
        {
            turned = Some(Orientation::default());
        }
        if widgets::button(ui, Variant::Ghost, Size::Sm, None, "Turn over")
            .on_hover_text("machine the other side: turn the layout over about X")
            .clicked()
        {
            turned = Some(flipped);
        }
    });
    form(ui, ("orientation", k), |ui| {
        d.row(
            ui,
            &topics::UP_Z,
            &format!("place.{k}.orientation.z"),
            |ui| {
                axis_combo(ui, ("place-up", k), &mut o.z, None);
            },
        );
        let z = o.z;
        d.row(
            ui,
            &topics::ALONG_X,
            &format!("place.{k}.orientation.x"),
            |ui| {
                axis_combo(ui, ("place-along", k), &mut o.x, Some(z));
            },
        );
    });
    if let Some(t) = turned {
        *o = t;
    }
    if o.z != z_was && o.check().is_err() {
        // The Z choice took X's axis: move X to the next square one.
        if let Some(x) = Axis::ALL
            .into_iter()
            .find(|a| Orientation { z: o.z, x: *a }.check().is_ok())
        {
            o.x = x;
        }
    }
}

/// The layout a place holds, `layout`, chosen among `layouts` in the list
/// kept as `id`: another chosen, the place holds that one the same way up
/// where it was.
fn layout_choice(ui: &mut egui::Ui, id: impl egui::AsId, layout: &mut String, layouts: &[String]) {
    let shown = if layout.is_empty() {
        "none".to_string()
    } else {
        layout.clone()
    };
    let mut chosen = None;
    choice::Select::new(id, shown).show(ui, |list| {
        for l in layouts {
            if list.option(*l == *layout, l.as_str()) {
                chosen = Some(l.clone());
            }
        }
    });
    if let Some(l) = chosen {
        *layout = l;
    }
}

/// Where the setup's material starts: a fresh block, or what one of
/// `offered`, the setups it may start from, left. One the job does not take,
/// as a file may name, shows as it is, to be chosen again.
fn starts_from(ui: &mut egui::Ui, value: &mut Option<String>, offered: &[String]) {
    const FRESH: &str = "A fresh block";
    let left = |name: &str| format!("What '{name}' left");
    let shown = value.as_deref().map_or_else(|| FRESH.to_string(), left);
    let mut options = vec![None];
    options.extend(offered.iter().cloned().map(Some));
    let name = |v: &Option<String>| v.as_deref().map_or_else(|| FRESH.to_string(), left);
    let mut chosen = value.clone();
    choice::Select::new("starts-from", shown).show(ui, |list| {
        for o in &options {
            if list.option(*value == *o, name(o)) {
                chosen = o.clone();
            }
        }
    });
    *value = chosen;
}

fn axis_combo(ui: &mut egui::Ui, id: impl egui::AsId, value: &mut Axis, square_to: Option<Axis>) {
    let mut chosen = *value;
    choice::Select::new(id, value.label()).show(ui, |list| {
        for a in Axis::ALL {
            let ok = square_to.is_none_or(|z| Orientation { z, x: a }.check().is_ok());
            list.enabled(ok, |list| {
                if list.option(chosen == a, a.label()) {
                    chosen = a;
                }
            });
        }
    });
    *value = chosen;
}
