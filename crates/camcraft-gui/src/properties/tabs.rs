//! A layout's tabs, on its panel: bridges of stock that hold each of its
//! models to the stock round it, which every operation of every setup that
//! holds the layout leaves standing ([decision 0120]).
//!
//! [decision 0120]: ../../../../docs/decisions/0120-tabs-on-the-layout.md

use camcraft_core::job::limits::tabs as limits;
use camcraft_core::job::quantity::Quantity;
use camcraft_core::job::{TabShape, Tabs};
use eframe::egui;

use crate::document::Document;
use crate::help::topics::layout as topics;
use crate::ui::field::choice;
use crate::ui::form::Form;
use crate::ui::measure::Measure;
use crate::ui::widgets::{self, hint};

/// Layout `name`'s tabs: a box to leave them, and their shape and size.
pub(super) fn rows(ui: &mut egui::Ui, doc: &mut Document, m: Measure, name: &str) {
    let Some(layout) = doc.job.layout_mut(name) else {
        return;
    };
    let mut default = layout.clone();
    default.tabs = None;
    let mut d = Form::of(&*layout, &default);
    widgets::section(ui, "Tabs");
    d.optional_group_from(
        ui,
        &topics::TABS,
        ("tabs", "Leave tabs to hold the models"),
        &mut layout.tabs,
        || Tabs::starting(m.length_unit()),
    );
    if let Some(t) = &mut layout.tabs {
        widgets::sub_form(ui, "tabs", |ui| {
            d.row(ui, &topics::TAB_SHAPE, "tabs.shape", |ui| {
                choice::select(
                    ui,
                    "tab-shape",
                    &mut t.shape,
                    &[TabShape::Rectangular, TabShape::Triangular],
                    |s| match s {
                        TabShape::Rectangular => "rectangular",
                        TabShape::Triangular => "triangular: ramped, no plunge",
                    },
                );
            });
            d.row(ui, &topics::TAB_WIDTH, "tabs.width", |ui| {
                ui.add(
                    m.field(&mut t.width, Quantity::Length)
                        .within(limits::WIDTH),
                );
            });
            d.row(ui, &topics::TAB_HEIGHT, "tabs.height", |ui| {
                ui.add(
                    m.field(&mut t.height, Quantity::Length)
                        .within(limits::HEIGHT),
                );
            });
            d.row(ui, &topics::TAB_SPACING, "tabs.spacing", |ui| {
                ui.add(
                    m.field(&mut t.spacing, Quantity::Length)
                        .within(limits::SPACING)
                        .prefix("about"),
                );
            });
            d.row(ui, &topics::TAB_OPENINGS, "tabs.openings", |ui| {
                choice::toggle(ui, &mut t.openings, "round holes and windows too");
            });
        });
        hint(
            ui,
            "Tabs are spaced evenly round each model's outline, seen from above, and stand up \
             from the lowest stock left there. Clearing cuts go round them, and the other cuts, \
             except drilling, go over them.",
        );
    }
    d.apply(layout);
}
