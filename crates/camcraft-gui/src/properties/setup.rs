//! A setup's panel: the layout it holds and which of its parts it machines,
//! and what holds it (Parts: its fixtures are in [`fixtures`]), and which way
//! up it holds the layout and where zero is (Position). Its stocks are its
//! layout's ([decision 0091]). What the machine is told is its NC programs'
//! ([decision 0075]): a line says which write it, each a way to it.
//!
//! [decision 0075]: ../../../../docs/decisions/0075-nc-programs.md
//! [decision 0091]: ../../../../docs/decisions/0091-layouts.md

use camcraft_core::job::{LayoutPlace, Setup};
use camcraft_core::setup::frame::{Axis, Orientation};
use eframe::egui;

use super::parts::{Names, names_with, row};
use super::{PropAction, ViewPicks, cannot_generate, fixtures, header, work_zero};
use crate::document::{Document, Selection};
use crate::help::topics::setup as topics;
use crate::picking::slots::Slot;
use crate::ui::field::choice;
use crate::ui::form::Form;
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::widgets::{self, Size, Tab, Variant, form, hint};

/// Which tab a setup shows: the same for every setup, so moving between them
/// keeps the place.
const TAB: &str = "setup-tab";

/// The setup's tabs, by their place: what it machines and from what, and how
/// the part sits and where zero is.
const PARTS: usize = 0;
const POSITION: usize = 1;

/// Setup `name`'s panel. The fixture its Parts tab lights in the view, if
/// any ([`fixtures::show`]).
pub(super) fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    m: Measure,
    name: &str,
    picks: ViewPicks<'_>,
    actions: &mut Vec<PropAction>,
) -> Option<String> {
    if doc.setup(name).is_none() {
        doc.selection = Selection::Setups;
        return None;
    }
    let id = ui.id().with(("setup", name));
    if header(ui, "Setup", id, name, (doc, Selection::Setup(name.into()))) {
        return None;
    }
    cannot_generate(ui, doc, name);
    written_by(ui, doc, name);

    // Picking in the view needs the setup laid out: a layout with a part and
    // a stock to lay out.
    let laid_out = doc
        .setups
        .get(name)
        .and_then(|s| s.ready.as_ref())
        .is_some_and(|l| l.prepared.is_ok());
    let why_not = (!laid_out).then_some("give the setup's layout a part and a stock first");
    let layout_names: Vec<String> = doc.job.layouts.iter().map(|l| l.name.clone()).collect();
    let held = doc.setup(name).and_then(|s| doc.job.layout_of(s));
    // Its layout's parts, and those it machines.
    let part_names: Vec<String> =
        held.map_or_else(Vec::new, |l| l.models().map(str::to_string).collect());
    let machined: Vec<String> = match (doc.setup(name), held) {
        (Some(s), Some(l)) => s.machined(l).into_iter().map(str::to_string).collect(),
        _ => Vec::new(),
    };
    let stock_names: Vec<String> = held.map_or_else(Vec::new, |l| {
        l.stocks.iter().map(|x| x.name.clone()).collect()
    });
    let origin_lost = picks
        .shown
        .and_then(|s| s.origin.as_ref())
        .is_some_and(Result::is_err);
    // What each setting shows as changed from, and goes back to.
    let def = doc.setup_defaults(name)?;
    let of = camcraft_core::job::ExpressionOf::Setup(name.to_string());
    let formulas = doc
        .setup(name)
        .map(|s| crate::ui::formulas::of(doc, &of, s, None, m))?;
    // The setups it may start from: those the job would take.
    let offered = doc.starts_offered(name);
    let s = doc.setup_mut(name)?;
    let mut d = Form::of(&*s, &def).formulas(formulas);

    let tabs = [
        Tab::new("Parts")
            .count(machined.len())
            .flagged(machined.is_empty() || stock_names.is_empty()),
        Tab::new("Position").flagged(origin_lost),
    ];
    let picking = match picks.armed {
        Some(Slot::Models { .. } | Slot::PlaceFixture { .. }) => Some(PARTS),
        Some(Slot::WorkZero { .. }) => Some(POSITION),
        _ => None,
    };
    let page = widgets::remembered_tabs(ui, egui::Id::new(TAB), &tabs, 0, picking);
    // Another tab chosen while picking stops it: what is picked is out of sight.
    if picking.is_some_and(|p| p != page) {
        actions.push(PropAction::Disarm);
    }
    // Drawn once the setup's own settings are put back: they edit the job
    // through the document.
    let mut fixtures_shown = false;
    match page {
        PARTS => {
            fixtures_shown = true;
            form(ui, "layout", |ui| {
                d.row(ui, &topics::LAYOUT, "place.0.layout", |ui| {
                    layout_choice(ui, s, &layout_names);
                });
            });
            ui.add_space(theme::SPACE_3);
            let mut list = machined.clone();
            let last = machined.len() == 1;
            names_with(
                ui,
                &Names {
                    id: id.with("models"),
                    title: "Parts machined",
                    topic: None,
                    all: &part_names,
                    empty: "Its layout has no parts yet: add models to machine them.",
                    pick: Some((
                        Slot::Models {
                            setup: name.to_string(),
                        },
                        why_not,
                    )),
                    more: Some((
                        "Add model files…",
                        PropAction::AddModels(Some(name.to_string())),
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
            ui.add_space(theme::SPACE_3);
            hint(
                ui,
                &match stock_names.as_slice() {
                    [] => "Its layout has no stock yet: the setup needs material to cut.".into(),
                    names => format!("Cut from its layout's {}.", names.join(", ")),
                },
            );
            ui.add_space(theme::SPACE_4);
            form(ui, "starts-from", |ui| {
                d.row(ui, &topics::STARTS_FROM, "starts_from", |ui| {
                    starts_from(ui, &mut s.starts_from, &offered);
                });
            });
            if let Some(from) = &s.starts_from {
                ui.add_space(theme::SPACE_2);
                hint(
                    ui,
                    &format!(
                        "Simulated, checked and played back from what '{from}' left of the \
                         block, and generated after it."
                    ),
                );
            }
        }
        _ => {
            if let Some(place) = s.places.first_mut() {
                orientation(ui, &mut d, &mut place.orientation);
            } else {
                hint(ui, "It holds no layout to turn: choose one under Parts.");
            }
            ui.add_space(theme::SPACE_4);
            work_zero::show(ui, &mut d, m, name, &mut s.origin, picks, actions);
        }
    }
    d.apply(s);
    if !fixtures_shown {
        return None;
    }
    ui.add_space(theme::SPACE_4);
    fixtures::show(ui, doc, m, name, (picks, why_not), actions)
}

/// Which NC programs write setup `name`, each a link that selects it, and,
/// where it is generated for more than one machine, which it is shown as
/// generated for; or that none writes it, with a way to the Outputs group.
fn written_by(ui: &mut egui::Ui, doc: &mut Document, name: &str) {
    let writers: Vec<String> = doc.job.outputs_of(name).map(|o| o.name.clone()).collect();
    let mut go = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if writers.is_empty() {
            ui.label(widgets::hint_text(
                "No NC program writes this setup: tick it in one under ",
            ));
            if ui.link("Outputs").clicked() {
                go = Some(Selection::Outputs);
            }
            ui.label(widgets::hint_text("."));
            return;
        }
        ui.label(widgets::hint_text("Written by "));
        for (i, w) in writers.iter().enumerate() {
            if i > 0 {
                ui.label(widgets::hint_text(", "));
            }
            if ui.link(w).on_hover_text("its NC program").clicked() {
                go = Some(Selection::Output(w.clone()));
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
            &format!("Shown as generated for {shown}: select an NC program to see its machine's."),
        );
    }
    if let Some(selection) = go {
        doc.selection = selection;
    }
    ui.add_space(theme::SPACE_3);
}

/// Which way the part sits: the model directions that become the machine's Z and X.
fn orientation(ui: &mut egui::Ui, d: &mut Form<Setup>, o: &mut Orientation) {
    let mut turned = None;
    let flipped = o.flipped();
    widgets::card(
        ui,
        Some("Orientation"),
        |ui| {
            if widgets::button(ui, Variant::Ghost, Size::Sm, None, "As modelled").clicked() {
                turned = Some(Orientation::default());
            }
            if widgets::button(ui, Variant::Ghost, Size::Sm, None, "Turn over")
                .on_hover_text("machine the other side: turn the part over about X")
                .clicked()
            {
                turned = Some(flipped);
            }
        },
        |ui| {
            form(ui, "orientation", |ui| {
                d.row(ui, &topics::UP_Z, "place.0.orientation.z", |ui| {
                    axis_combo(ui, "orient-z", &mut o.z, None);
                });
                let z = o.z;
                d.row(ui, &topics::ALONG_X, "place.0.orientation.x", |ui| {
                    axis_combo(ui, "orient-x", &mut o.x, Some(z));
                });
            });
        },
    );
    if let Some(t) = turned {
        *o = t;
    }
    if o.check().is_err() {
        // The Z choice took X's axis: move X to the next square one.
        if let Some(x) = Axis::ALL
            .into_iter()
            .find(|a| Orientation { z: o.z, x: *a }.check().is_ok())
        {
            o.x = x;
        }
    }
}

/// The layout setup `s` holds, chosen among `layouts`: another chosen, it
/// holds that one the same way up, and machines every part of it, as the
/// parts it named were the other's.
fn layout_choice(ui: &mut egui::Ui, s: &mut Setup, layouts: &[String]) {
    let now = s.layout().unwrap_or_default().to_string();
    let shown = if now.is_empty() { "none" } else { now.as_str() };
    let mut chosen = None;
    choice::Select::new("setup-layout", shown).show(ui, |list| {
        for l in layouts {
            if list.option(*l == now, l.as_str()) {
                chosen = Some(l.clone());
            }
        }
    });
    if let Some(l) = chosen.filter(|l| *l != now) {
        let place = match s.places.first() {
            Some(p) => LayoutPlace {
                layout: l,
                ..p.clone()
            },
            None => LayoutPlace::of(l),
        };
        s.places = vec![place];
        s.models.clear();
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

fn axis_combo(ui: &mut egui::Ui, id: &str, value: &mut Axis, square_to: Option<Axis>) {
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
