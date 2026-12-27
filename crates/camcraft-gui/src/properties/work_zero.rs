//! Where a setup's work zero is, chosen the way a machinist says it: a corner or
//! side of the stock (or of the models' box) from a small top view, a height,
//! and an offset from there; or a point picked on the part in the view.

use camcraft_job::limits::setup as limits;
use camcraft_job::quantity::Quantity;
use camcraft_job::{Along, BoxOf, Job, Origin, PinRole, Setup};
use eframe::egui;

use super::{PropAction, ViewPicks};
use crate::picking::describe::describe_box_point;
use crate::picking::slots::Slot;
use camcraft_ui::field::choice;
use camcraft_ui::form::Form;
use camcraft_ui::help::Help;
use camcraft_ui::help::topics::setup as topics;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::typed;
use camcraft_ui::widgets::{self, Icon, Size, Variant, error, form, hint};

/// What the work zero is measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum On {
    Stock,
    ModelBox,
    ModelZero,
    Picked,
}

impl On {
    fn of(origin: &Origin) -> Self {
        match origin {
            Origin::BoxPoint {
                of: BoxOf::Stock, ..
            } => On::Stock,
            Origin::BoxPoint {
                of: BoxOf::Model, ..
            } => On::ModelBox,
            Origin::ModelOrigin { .. } => On::ModelZero,
            Origin::Point { .. } => On::Picked,
        }
    }

    fn name(self) -> &'static str {
        match self {
            On::Stock => "the stock",
            On::ModelBox => "the models' box",
            On::ModelZero => "the model's zero",
            On::Picked => "a point picked on a model",
        }
    }
}

/// What a setup has to do with dowel pins, as the work zero card says it
/// (decision 0125).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum OnPins {
    /// It bores the holes, into the spoilboard, that setup `located` is set
    /// on.
    Bores { located: String },
    /// Its block is set on the pins in the holes setup `from` bores, and
    /// keeps that setup's X and Y zero. `offsets` are the work offsets this
    /// setup and that one are cut at, where an NC program writes both.
    On {
        from: String,
        offsets: Option<(u8, u8)>,
    },
}

impl OnPins {
    /// What setup `index` of `job` has to do with dowel pins, if anything.
    pub(super) fn of(job: &Job, index: usize) -> Option<Self> {
        Some(match job.pin_role(index)? {
            PinRole::Bores { located } => OnPins::Bores { located },
            PinRole::On { from } => OnPins::On {
                from,
                offsets: job.pinned_offsets(index, None),
            },
        })
    }
}

/// The work zero card for setup `setup`, which has to do with dowel pins as
/// `pins` says.
pub(super) fn show(
    ui: &mut egui::Ui,
    d: &mut Form<Setup>,
    m: Measure,
    (setup, pins): (&str, Option<&OnPins>),
    origin: &mut Origin,
    picks: ViewPicks<'_>,
    actions: &mut Vec<PropAction>,
) {
    let on_pins = matches!(pins, Some(OnPins::On { .. }));
    let slot = Slot::WorkZero {
        setup: setup.to_string(),
    };
    widgets::card(
        ui,
        Some("Work zero"),
        |ui| {
            if picks.armed == Some(&slot) {
                if widgets::button(ui, Variant::Primary, Size::Sm, None, "Done").clicked() {
                    actions.push(PropAction::Disarm);
                }
            } else if widgets::button(
                ui,
                Variant::Ghost,
                Size::Sm,
                Some(Icon::MousePointerClick),
                "Select in view…",
            )
            .on_hover_text("a corner, a round edge's centre, or a corner or side of the stock")
            .clicked()
            {
                actions.push(PropAction::Arm(slot.clone()));
            }
        },
        |ui| {
            on_row(ui, d, origin);
            ui.add_space(theme::SPACE_3);
            match origin {
                Origin::BoxPoint { of, x, y, z, .. } => {
                    ui.horizontal(|ui| {
                        // On pins, X and Y are the setup's that bored the
                        // holes: only the height is chosen here.
                        if !on_pins {
                            if let Some((ax, ay)) =
                                box_grid(ui, Some((*x, *y)), &topics::WORK_ZERO_POINT)
                            {
                                (*x, *y) = (ax, ay);
                            }
                            d.reset(ui, "origin.x,origin.y");
                            ui.add_space(theme::SPACE_4);
                        }
                        ui.vertical(|ui| {
                            let heights = [
                                (Along::Max, "Top"),
                                (Along::Center, "Middle"),
                                (Along::Min, "Bottom"),
                            ];
                            typed::named("origin.z", || choice::segmented(ui, z, &heights))
                                .help(&topics::WORK_ZERO_HEIGHT);
                            d.reset(ui, "origin.z");
                        });
                    });
                    if !on_pins {
                        hint(ui, &box_zero_words(*of, *x, *y, *z));
                    }
                }
                Origin::Point { .. } => picked_row(ui, origin, picks),
                Origin::ModelOrigin { .. } => {
                    hint(ui, "The zero in the model's file, turned with the model.");
                }
            }
            match pins {
                Some(OnPins::On { from, offsets }) => {
                    ui.add_space(theme::SPACE_2);
                    hint(ui, &pinned_words(origin, from, *offsets));
                }
                Some(OnPins::Bores { located }) => {
                    ui.add_space(theme::SPACE_2);
                    hint(ui, &bores_words(located));
                }
                None => {}
            }
            ui.add_space(theme::SPACE_3);
            offset(ui, d, m, origin);
        },
    );
}

/// Where a work zero on a box is, in words, and where to touch the tool off
/// for it: on the bed for one on the stock's bottom, which stands there.
fn box_zero_words(of: BoxOf, x: Along, y: Along, z: Along) -> String {
    let what = match of {
        BoxOf::Stock => "stock",
        BoxOf::Model => "models' box",
    };
    let at = format!(
        "The work zero is at the {} of the {what}.",
        describe_box_point(x, y, z)
    );
    let touch = match (of, z) {
        (BoxOf::Stock, Along::Min) => {
            "That is on the bed, so touch the tool off on the bed, not on the stock's top."
        }
        (BoxOf::Stock, Along::Max) => "Touch the tool off on the stock's top, not on the bed.",
        _ => "Touch the tool off at the same height on the machine.",
    };
    format!("{at} {touch}")
}

/// What to do at the machine for a setup whose block is set on dowel pins in
/// the holes setup `from` bored, its work zero at `origin`: set the block on
/// the pins, keep the X and Y zero that setup left, copied from its work
/// offset to this one's where `offsets` (this one's, that one's) differ, and
/// touch off only Z, where the origin puts it. Nothing says to find X or Y
/// on the block, which the pins have already placed.
fn pinned_words(origin: &Origin, from: &str, offsets: Option<(u8, u8)>) -> String {
    let mut out = String::from("Set the block on the two pins. ");
    match offsets {
        Some((here, there)) if here != there => out.push_str(&format!(
            "Keep the X and Y zero that '{from}' set on G{there}. This setup is cut on G{here}, \
             so copy X and Y from G{there} to G{here}. "
        )),
        Some((_, there)) => {
            out.push_str(&format!(
                "Keep the X and Y zero that '{from}' set on G{there}. "
            ));
        }
        None => out.push_str(&format!("Keep the X and Y zero that '{from}' set. ")),
    }
    out.push_str("Do not touch off X or Y on the block. ");
    let z = match origin {
        Origin::BoxPoint {
            of: BoxOf::Stock,
            z: Along::Max,
            ..
        } => "Touch off only Z, on the stock's top.".to_string(),
        Origin::BoxPoint {
            of: BoxOf::Stock,
            z: Along::Min,
            ..
        } => "Touch off only Z, on the bed under the stock.".to_string(),
        Origin::BoxPoint {
            of: BoxOf::Stock,
            z: Along::Center,
            ..
        } => "Touch off only Z, halfway up the stock.".to_string(),
        Origin::BoxPoint { z, .. } => {
            let at = match z {
                Along::Max => "top",
                Along::Center => "middle",
                Along::Min => "bottom",
            };
            format!("Touch off only Z, at the height of the {at} of the models' box.")
        }
        Origin::ModelOrigin { .. } => {
            "Touch off only Z, at the height of the model's zero.".to_string()
        }
        Origin::Point { .. } => "Touch off only Z, at the height of the picked point.".to_string(),
    };
    out.push_str(&z);
    out
}

/// What to keep in mind for a setup that bores the pin holes setup
/// `located` is set on: they go into the spoilboard, so it must not move
/// until that setup is cut.
fn bores_words(located: &str) -> String {
    format!(
        "This setup bores the pin holes for '{located}' through the stock and into the \
         spoilboard. Leave the spoilboard in place until '{located}' is cut."
    )
}

/// "On [the stock ▾]": what the work zero is measured from. A picked point is
/// chosen by picking, so it is shown but not offered.
fn on_row(ui: &mut egui::Ui, d: &mut Form<Setup>, origin: &mut Origin) {
    let on = On::of(origin);
    let offset = origin.offset();
    ui.horizontal(|ui| {
        let label = widgets::hint_text(topics::WORK_ZERO_ON.title);
        ui.label(d.tint(label, "origin.kind,origin.of"))
            .help(&topics::WORK_ZERO_ON);
        let select = choice::Select::new("origin-on", on.name());
        typed::named("origin.kind,origin.of", || {
            select.show(ui, |list| {
                for choice in [On::Stock, On::ModelBox, On::ModelZero] {
                    if list.option(on == choice, choice.name()) {
                        *origin = match choice {
                            On::ModelZero => Origin::ModelOrigin { offset },
                            _ => {
                                let of = if choice == On::Stock {
                                    BoxOf::Stock
                                } else {
                                    BoxOf::Model
                                };
                                match origin {
                                    // Keep the point on the box when only the box changes.
                                    Origin::BoxPoint { x, y, z, .. } => Origin::BoxPoint {
                                        of,
                                        x: *x,
                                        y: *y,
                                        z: *z,
                                        offset,
                                    },
                                    _ => Origin::corner(of).with_offset(offset),
                                }
                            }
                        };
                    }
                }
            })
        })
        .help(&topics::WORK_ZERO_ON);
        d.reset(ui, "origin.kind,origin.of");
    });
}

/// The box seen from above: nine points, X to the right and Y away, the one
/// `chosen` filled. The point clicked, if one was: a work zero or a model's
/// origin goes over it.
pub(super) fn box_grid(
    ui: &mut egui::Ui,
    chosen: Option<(Along, Along)>,
    topic: &camcraft_ui::help::Topic,
) -> Option<(Along, Along)> {
    const SIDE: f32 = 104.0;
    const INSET: f32 = 16.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(SIDE, SIDE), egui::Sense::click());
    let inner = rect.shrink(INSET);
    let along = [Along::Min, Along::Center, Along::Max];
    let at = |ax: Along, ay: Along| {
        let f = |a: Along| match a {
            Along::Min => 0.0,
            Along::Center => 0.5,
            Along::Max => 1.0,
        };
        egui::pos2(
            inner.left() + inner.width() * f(ax),
            inner.bottom() - inner.height() * f(ay),
        )
    };
    let nearest = response.hover_pos().and_then(|p| {
        along
            .iter()
            .flat_map(|ax| along.iter().map(move |ay| (*ax, *ay)))
            .map(|(ax, ay)| ((ax, ay), at(ax, ay).distance(p)))
            .filter(|(_, d)| *d < INSET * 1.5)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(xy, _)| xy)
    });
    let clicked = nearest.filter(|_| response.clicked());
    let chosen = clicked.or(chosen);
    let painter = ui.painter();
    painter.rect(
        inner,
        theme::RADIUS_SM,
        theme::egui_color(theme::surface_1()),
        egui::Stroke::new(1.0, theme::egui_color(theme::border_strong())),
        egui::StrokeKind::Middle,
    );
    for ax in along {
        for ay in along {
            let p = at(ax, ay);
            if chosen == Some((ax, ay)) {
                painter.circle_filled(p, 5.0, theme::egui_color(theme::accent()));
            } else if nearest == Some((ax, ay)) {
                painter.circle_filled(p, 4.0, theme::egui_color(theme::HOVER));
            } else {
                painter.circle_stroke(
                    p,
                    3.5,
                    egui::Stroke::new(1.0, theme::egui_color(theme::text_3())),
                );
            }
        }
    }
    // Which way is which: X to the right, Y away from the operator.
    let small = egui::FontId::monospace(theme::TEXT_XS);
    let faint = theme::egui_color(theme::text_4());
    painter.text(
        egui::pos2(inner.right() + 6.0, inner.bottom() + 4.0),
        egui::Align2::LEFT_TOP,
        "X",
        small.clone(),
        faint,
    );
    painter.text(
        egui::pos2(inner.left() - 6.0, inner.top() - 4.0),
        egui::Align2::RIGHT_BOTTOM,
        "Y",
        small,
        faint,
    );
    // Named for a screen reader, and for the pictures' checks.
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Other,
            true,
            format!("{}, seen from above", topic.title),
        )
    });
    response.help(topic);
    clicked
}

/// A point picked on the part: what it is, or why it cannot be found, and a way
/// back to the stock's corner.
fn picked_row(ui: &mut egui::Ui, origin: &mut Origin, picks: ViewPicks<'_>) {
    let mut back = false;
    ui.horizontal(|ui| {
        match picks.shown.and_then(|s| s.origin.as_ref()) {
            Some(Ok(what)) => {
                ui.label(what);
            }
            Some(Err(why)) => {
                error(ui, why);
            }
            None => {
                hint(ui, "the model is not loaded yet");
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            back = widgets::icon_button(ui, Icon::X, "back to a corner of the stock").clicked();
        });
    });
    if back {
        *origin = Origin::stock_corner().with_offset(origin.offset());
    }
}

/// The offset from the chosen point, folded away while it is nothing.
fn offset(ui: &mut egui::Ui, d: &mut Form<Setup>, m: Measure, origin: &mut Origin) {
    let offset = match origin {
        Origin::ModelOrigin { offset }
        | Origin::BoxPoint { offset, .. }
        | Origin::Point { offset, .. } => offset,
    };
    let summary = format!(
        "Offset  {}, {}, {}",
        m.number(offset[0], 2),
        m.number(offset[1], 2),
        m.length(offset[2], 2)
    );
    let id = ui.make_persistent_id("work-zero-offset");
    let moved = offset.iter().any(|v| *v != 0.0);
    egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, moved)
        .show_header(ui, |ui| {
            ui.label(egui::RichText::new(summary).color(theme::egui_color(theme::text_2())));
        })
        .body(|ui| {
            form(ui, "work-zero-offset-fields", |ui| {
                for (k, (label, v)) in ["X", "Y", "Z"]
                    .into_iter()
                    .zip(offset.iter_mut())
                    .enumerate()
                {
                    let path = format!("origin.offset.{k}");
                    d.row_as(ui, label, &topics::WORK_ZERO_OFFSET, &path, |ui| {
                        ui.add(m.field(v, Quantity::Length).within(limits::OFFSET));
                    });
                }
            });
        });
}

#[cfg(test)]
mod tests;
