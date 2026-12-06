//! A setup's panel: what it machines and from what, and what holds it (Parts:
//! its fixtures are in [`fixtures`]), and how the part
//! sits and where zero is (Position). What the machine is told is its NC
//! programs' ([decision 0075]): a line says which write it, each a way to it.
//!
//! [decision 0075]: ../../../../docs/decisions/0075-nc-programs.md

use camcraft_core::job::Setup;
use camcraft_core::setup::frame::{Axis, Orientation};
use eframe::egui;

use super::parts::{Names, names};
use super::{PropAction, ViewPicks, cannot_generate, fixtures, header, renamed, work_zero};
use crate::document::{Document, Selection};
use crate::help::topics::setup as topics;
use crate::picking::slots::Slot;
use crate::ui::defaults::Defaults;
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
    if let Some(to) = header(
        ui,
        "Setup",
        id,
        name,
        (doc.id, Selection::Setup(name.into())),
    ) {
        let r = doc.rename_setup(name, &to);
        renamed(doc, r);
        return None;
    }
    cannot_generate(ui, doc, name);
    written_by(ui, doc, name);

    // Picking in the view needs the setup laid out: a model and a stock to lay out.
    let laid_out = doc
        .setups
        .get(name)
        .and_then(|s| s.layout.as_ref())
        .is_some_and(|l| l.prepared.is_ok());
    let why_not = (!laid_out).then_some("give the setup a model and a stock first");
    let model_names: Vec<String> = doc.job.models.iter().map(|x| x.name.clone()).collect();
    let stock_names: Vec<String> = doc.job.stocks.iter().map(|x| x.name.clone()).collect();
    let origin_lost = picks
        .shown
        .and_then(|s| s.origin.as_ref())
        .is_some_and(Result::is_err);
    // What each setting shows as changed from, and goes back to.
    let Some(def) = doc.setup_defaults(name) else {
        return None;
    };
    let of = camcraft_core::job::ExpressionOf::Setup(name.to_string());
    let Some(formulas) = doc
        .setup(name)
        .map(|s| crate::ui::formulas::of(doc, &of, s, m))
    else {
        return None;
    };
    // The setups it may start from: those the job would take.
    let offered = doc.starts_offered(name);
    let Some(s) = doc.setup_mut(name) else {
        return None;
    };
    let mut d = Defaults::of(&*s, &def).formulas(formulas);

    let tabs = [
        Tab::new("Parts")
            .count(s.models.len())
            .flagged(s.models.is_empty() || s.stocks.is_empty()),
        Tab::new("Position").flagged(origin_lost),
    ];
    let picking = match picks.armed {
        Some(Slot::Models { .. } | Slot::Stocks { .. } | Slot::PlaceFixture { .. }) => Some(PARTS),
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
            let out = names(
                ui,
                &Names {
                    id: id.with("models"),
                    title: "Models",
                    topic: None,
                    all: &model_names,
                    empty: "None yet: add some to machine them.",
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
                &mut s.models,
                picks,
                actions,
            );
            // Taken out, its picks go with it, as removing it from the job
            // takes them: the setup could not read them, and would not run.
            if let Some(model) = out {
                s.take_model_out(&model);
            }
            ui.add_space(theme::SPACE_4);
            names(
                ui,
                &Names {
                    id: id.with("stocks"),
                    title: "Stock",
                    topic: None,
                    all: &stock_names,
                    empty: "None yet: the setup needs material to cut.",
                    pick: Some((
                        Slot::Stocks {
                            setup: name.to_string(),
                        },
                        why_not,
                    )),
                    more: None,
                    withheld: None,
                },
                &mut s.stocks,
                picks,
                actions,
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
            orientation(ui, &mut d, &mut s.orientation);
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
fn orientation(ui: &mut egui::Ui, d: &mut Defaults<Setup>, o: &mut Orientation) {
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
                d.row(ui, &topics::UP_Z, "orientation.z", |ui| {
                    axis_combo(ui, "orient-z", &mut o.z, None);
                });
                let z = o.z;
                d.row(ui, &topics::ALONG_X, "orientation.x", |ui| {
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

/// Where the setup's material starts: a fresh block, or what one of
/// `offered`, the setups it may start from, left. One the job does not take,
/// as a file may name, shows as it is, to be chosen again.
fn starts_from(ui: &mut egui::Ui, value: &mut Option<String>, offered: &[String]) {
    const FRESH: &str = "A fresh block";
    let left = |name: &str| format!("What '{name}' left");
    let shown = value.as_deref().map_or_else(|| FRESH.to_string(), left);
    egui::ComboBox::from_id_salt("starts-from")
        .selected_text(shown)
        .show_ui(ui, |ui| {
            ui.selectable_value(value, None, FRESH);
            for name in offered {
                ui.selectable_value(value, Some(name.clone()), left(name));
            }
        });
}

fn axis_combo(ui: &mut egui::Ui, id: &str, value: &mut Axis, square_to: Option<Axis>) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(value.label())
        .show_ui(ui, |ui| {
            for a in Axis::ALL {
                let ok = square_to.is_none_or(|z| Orientation { z, x: a }.check().is_ok());
                ui.add_enabled_ui(ok, |ui| {
                    ui.selectable_value(value, a, a.label());
                });
            }
        });
}
