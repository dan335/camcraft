//! What a setup is made of: the model panel, a model's shape; the part panel,
//! a model where a layout places it ([decision 0091]); and the list of names a
//! setup (or a stock) includes, with a way to add more from a filtered list or
//! by clicking them in the view. The stock panel is in `stock`.
//!
//! [decision 0091]: ../../../../docs/decisions/0091-layouts.md

use std::collections::BTreeMap;

use camcraft_geom::mesh::Aabb;
use camcraft_job::limits::model as limits;
use camcraft_job::quantity::Quantity;
use camcraft_job::{ExpressionOf, LayoutPart, LengthUnit, ModelDef, Repeat, Setup, Transform};
use eframe::egui;

use super::{PropAction, ViewPicks, header};
use crate::document::{Document, ModelMeasures, ModelSlot, Selection, is_stl};
use crate::picking::slots::Slot;
use camcraft_ui::field;
use camcraft_ui::field::choice;
use camcraft_ui::form::Form;
use camcraft_ui::help::topics::model as topics;
use camcraft_ui::help::{Help, Topic};
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::typed;
use camcraft_ui::widgets::{self, Icon, Size, Variant, error, form, hint, list_row_background};

/// A list of names included from a larger one: a card with each included name
/// and a way to take it out, and in its header a way to add more.
pub(super) struct Names<'a> {
    /// Where its popup's state is kept.
    pub id: egui::Id,
    /// The card's title.
    pub title: &'a str,
    /// The help its title shows, where it is a setting of its own.
    pub topic: Option<&'a Topic>,
    /// Every name that could be included, in order.
    pub all: &'a [String],
    /// What an empty list means.
    pub empty: &'a str,
    /// The slot that picks them in the view, and why it cannot, if it cannot.
    pub pick: Option<(Slot, Option<&'a str>)>,
    /// What the popup's last row asks for: files to add, for models.
    pub more: Option<(&'a str, PropAction)>,
    /// Names of `all` it may not include, and why, which the popup says
    /// where it has nothing else to offer: a model on another sheet, for a
    /// sheet's parts.
    pub withheld: Option<(&'a [String], &'a str)>,
}

impl<'a> Names<'a> {
    /// What its popup offers to add, with `included` in already: the rest
    /// of `all`, in order, but those withheld.
    pub(super) fn offered(&self, included: &[String]) -> Vec<&'a String> {
        let withheld = self.withheld.map_or(&[][..], |(w, _)| w);
        self.all
            .iter()
            .filter(|x| !included.contains(x) && !withheld.contains(x))
            .collect()
    }

    /// What its popup says when it offers nothing, with `included` in
    /// already: why, where it withholds any of the rest.
    pub(super) fn none_offered(&self, included: &[String]) -> &'a str {
        match self.withheld {
            Some((w, why)) if w.iter().any(|x| !included.contains(x)) => why,
            _ => "All of them are in already.",
        }
    }
}

/// `names` as a card, editing `included`. The name taken out, if one was.
pub(super) fn names(
    ui: &mut egui::Ui,
    n: &Names<'_>,
    included: &mut Vec<String>,
    picks: ViewPicks<'_>,
    actions: &mut Vec<PropAction>,
) -> Option<String> {
    names_with(ui, n, included, picks, actions, |ui, _, name| {
        row(ui, name, !n.all.iter().any(|x| x == name), true)
    })
}

/// As [`names`], each included name's row drawn by `each`, given its place
/// in the list and the name: whether its remove button was clicked.
pub(super) fn names_with(
    ui: &mut egui::Ui,
    n: &Names<'_>,
    included: &mut Vec<String>,
    picks: ViewPicks<'_>,
    actions: &mut Vec<PropAction>,
    mut each: impl FnMut(&mut egui::Ui, usize, &str) -> bool,
) -> Option<String> {
    let others = n.offered(included);
    let none = n.none_offered(included);
    let mut add = None;
    let mut remove = None;
    widgets::card_helped(
        ui,
        n.title,
        n.topic,
        |ui| {
            // Right to left: picking in the view, then adding from a list.
            if let Some((slot, why_not)) = &n.pick {
                if picks.armed == Some(slot) {
                    if widgets::button(ui, Variant::Primary, Size::Sm, None, "Done").clicked() {
                        actions.push(PropAction::Disarm);
                    }
                } else {
                    let r = ui
                        .add_enabled_ui(why_not.is_none(), |ui| {
                            widgets::icon_button(ui, Icon::MousePointerClick, "Select in view…")
                        })
                        .inner;
                    if r.clicked() {
                        actions.push(PropAction::Arm(slot.clone()));
                    }
                    if let Some(why) = why_not {
                        r.on_disabled_hover_text(*why);
                    }
                }
            }
            let button = widgets::button(ui, Variant::Ghost, Size::Sm, Some(Icon::Plus), "Add");
            egui::Popup::from_toggle_button_response(&button)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .align(egui::RectAlign::BOTTOM_END)
                .width(220.0)
                .show(|ui| {
                    add = add_list(ui, n, (&others, none), actions);
                });
        },
        |ui| {
            if included.is_empty() {
                hint(ui, n.empty);
            }
            for (i, name) in included.iter().enumerate() {
                if each(ui, i, name) {
                    remove = Some(i);
                }
            }
        },
    );
    if let Some(name) = add {
        included.push(name);
    }
    remove.map(|i| included.remove(i))
}

/// The popup's list: the names offered, `others`, filtered by what is typed,
/// or why there are none, `none`. The one clicked, if any.
fn add_list(
    ui: &mut egui::Ui,
    n: &Names<'_>,
    (others, none): (&[&String], &str),
    actions: &mut Vec<PropAction>,
) -> Option<String> {
    let filter_id = n.id.with("filter");
    // Opened again: the filter starts empty, and has the keyboard once.
    let pass = ui.ctx().cumulative_pass_nr();
    let opened = ui
        .data(|d| d.get_temp::<u64>(filter_id.with("drawn")))
        .is_none_or(|last| last + 1 < pass);
    ui.data_mut(|d| d.insert_temp(filter_id.with("drawn"), pass));
    let mut filter: String = if opened {
        String::new()
    } else {
        ui.data(|d| d.get_temp(filter_id)).unwrap_or_default()
    };
    let mut picked = None;
    if others.len() > 6 {
        let field_id = filter_id.with("field");
        ui.add(
            field::filter(&mut filter)
                .hint("filter")
                .id(field_id)
                .width(ui.available_width()),
        );
        if opened {
            ui.memory_mut(|m| m.request_focus(field_id));
        }
    }
    let wanted = filter.to_lowercase();
    let shown: Vec<&&String> = others
        .iter()
        .filter(|x| x.to_lowercase().contains(&wanted))
        .collect();
    egui::ScrollArea::vertical()
        .max_height(240.0)
        .show(ui, |ui| {
            if shown.is_empty() {
                hint(
                    ui,
                    if others.is_empty() {
                        none
                    } else {
                        "None match."
                    },
                );
            }
            for name in shown {
                if ui
                    .add(egui::Button::new(name.as_str()).frame(false))
                    .clicked()
                {
                    picked = Some((*name).clone());
                }
            }
        });
    if let Some((label, action)) = &n.more {
        ui.separator();
        if ui.add(egui::Button::new(*label).frame(false)).clicked() {
            actions.push(action.clone());
            ui.close();
        }
    }
    ui.data_mut(|d| d.insert_temp(filter_id, filter));
    picked
}

/// One included name, with a way to take it out at its right where it is
/// `removable`: whether it was.
pub(super) fn row(ui: &mut egui::Ui, name: &str, missing: bool, removable: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme::CONTROL_SM),
        egui::Sense::hover(),
    );
    let hovered = ui.rect_contains_pointer(rect);
    list_row_background(ui, rect, false, hovered);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(theme::SPACE_3, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let color = if missing {
        widgets::Level::Err.color()
    } else {
        theme::egui_color(theme::text_1())
    };
    child.label(egui::RichText::new(name).color(color));
    if missing {
        response.on_hover_text("not in the job");
    }
    let mut out = false;
    if removable {
        child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::icon_button(ui, Icon::X, "Remove").clicked() {
                out = true;
            }
        });
    }
    out
}

/// Model `name`'s panel: its file, or a box's size, and how it loaded; the
/// layouts it is a part of; and splitting a file of several parts.
pub(super) fn model(
    ui: &mut egui::Ui,
    doc: &mut Document,
    m: Measure,
    (name, picks): (&str, ViewPicks<'_>),
    actions: &mut Vec<PropAction>,
) {
    let Some(i) = doc.job.models.iter().position(|x| x.name == name) else {
        doc.select(Selection::Models);
        return;
    };
    let what = Selection::Model(name.to_string());
    if header(
        ui,
        "Model",
        ui.id().with(("model", name)),
        name,
        (doc, what),
    ) {
        return;
    }
    let failed = matches!(doc.models.get(name), Some(ModelSlot::Failed { .. }));
    let loaded = matches!(doc.models.get(name), Some(ModelSlot::Ready(..)));
    let part = doc.job.models.get(i).and_then(|def| doc.body_said(def));
    // Its box as drawn: while it is turned or scaled again, as the view
    // draws it, so its rows say what is seen and stay while it is placed.
    let about = doc
        .drawn_model(name)
        .zip(doc.job.models.get(i))
        .map(|((model, _, bounds), def)| About::of(ui, (model, bounds), def));
    let used = Used::of(doc, name);
    let measures = doc.measures_of(name);
    let of = ExpressionOf::Model(name.to_string());
    let formulas = doc
        .job
        .models
        .get(i)
        .map(|def| camcraft_ui::formulas::of(&doc.job, doc.faults_of(&of), def, None, m));
    if let (Some(def), Some(formulas)) = (doc.job.models.get_mut(i), formulas) {
        // Its own as it is, a box's size having no default to differ from,
        // but read as drawn: its rotation, scale and origin differ from that.
        let drawn = ModelDef {
            rotation: [0.0; 3],
            scale: 1.0,
            origin: None,
            ..def.clone()
        };
        let mut d = Form::of(&*def, &drawn).formulas(formulas);
        let turn_kept = def.expressions.keys().any(|k| k.starts_with("rotation"));
        // Another file asked for in place of its own, by the button under
        // its file's name.
        let mut browse = false;
        form(ui, "model", |ui| {
            if let Some(size) = &mut def.box_size {
                // A box made in the job: its size in place of a file.
                for (k, (axis, v)) in ["Size X", "Size Y", "Size Z"]
                    .into_iter()
                    .zip(size)
                    .enumerate()
                {
                    d.row_as(ui, axis, &topics::BOX_SIZE, &format!("box.{k}"), |ui| {
                        ui.add(m.field(v, Quantity::Length).within(limits::BOX));
                    });
                }
            } else if let Some(shape) = &mut def.shape {
                // A shape made in the job: its sizes in place of a file, as
                // a box's.
                for (key, _) in shape.sizes() {
                    let range = shape.range(key);
                    let (label, topic) = shape_size(key);
                    if let Some(v) = shape.size_mut(key) {
                        d.row_as(ui, label, topic, &format!("shape.{key}"), |ui| {
                            ui.add(m.field(v, Quantity::Length).within(range));
                        });
                    }
                }
            } else {
                widgets::key_label(ui, "File");
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(widgets::mono(&def.path, theme::TEXT_SM)).wrap());
                    browse = widgets::button(ui, Variant::Secondary, Size::Sm, None, "Browse…")
                        .on_hover_text("Choose another file for this model")
                        .clicked();
                });
                ui.end_row();
                if let Some(part) = &part {
                    widgets::row(ui, &topics::PART, |ui| ui.label(part.as_str()));
                }
                if is_stl(&def.path) {
                    widgets::row(ui, &topics::UNITS, |ui| {
                        let units = [
                            (Some(LengthUnit::Mm), "mm"),
                            (Some(LengthUnit::Inch), "inch"),
                        ];
                        typed::named("units", || choice::segmented(ui, &mut def.units, &units));
                    });
                }
            }
            turn_rows(ui, &mut d, m, def, turn_kept);
            let file_zero = about.as_ref().and_then(|a| a.origin.as_ref());
            origin_rows(ui, m, def, file_zero, (loaded, picks), actions);
        });
        // The small top view is taller than a form's row, which would
        // centre it over the rows round it: it stands between two forms.
        origin_on_box(ui, def);
        form(ui, "model-about", |ui| {
            // What is so of it, read only, under what is set: the settings
            // a model may gain come above.
            if let Some(about) = &about {
                about.rows(ui, m);
            }
            used.rows(ui);
        });
        d.apply(def);
        if browse {
            actions.push(PropAction::Locate(name.to_string()));
        }
        hint(
            ui,
            "Rotation, scale and origin set here apply in every layout that uses this model.",
        );
        ui.add_space(theme::SPACE_2);
        super::model_actions::model_faces(ui, doc, name, picks, actions);
    }

    if let Some(measures) = &measures {
        measures_rows(ui, measures);
    }
    if about.is_none() {
        ui.add_space(theme::SPACE_3);
        loaded_line(ui, m, doc.models.get(name));
    }
    if let Some(about) = &about {
        about.said(ui);
    }
    if used.layouts.is_empty() {
        ui.add_space(theme::SPACE_2);
        hint(ui, "No layout has it.");
    }
    if failed
        && widgets::button(ui, Variant::Secondary, Size::Sm, None, "Find it elsewhere…").clicked()
    {
        actions.push(PropAction::Locate(name.to_string()));
    }
    ui.add_space(theme::SPACE_2);
    super::model_actions::split(ui, doc, name);
}

/// A model's Origin: where its file has its zero, said, until a point of
/// its box is chosen ([`origin_on_box`]) or a corner is picked on it in the
/// view, On the model; ↺ goes back to its file's.
/// `file_zero` is where the zero is on it as loaded. Picking waits for the
/// model to be `loaded`.
fn origin_rows(
    ui: &mut egui::Ui,
    m: Measure,
    def: &mut ModelDef,
    file_zero: Option<&Origin>,
    (loaded, picks): (bool, ViewPicks<'_>),
    actions: &mut Vec<PropAction>,
) {
    use camcraft_job::OwnOrigin;
    widgets::row(ui, &topics::ORIGIN, |ui| {
        ui.horizontal_wrapped(|ui| {
            let said = match (&def.origin, file_zero) {
                (None, Some(o)) => format!("As in its file, {}", o.said(m)),
                (None, None) => "As in its file".to_string(),
                (Some(OwnOrigin::BoxPoint { x, y, z }), _) => format!(
                    "The {} of its box",
                    crate::picking::describe::describe_box_point(*x, *y, *z)
                ),
                (Some(OwnOrigin::Point { .. }), _) => "A corner picked on it".to_string(),
            };
            ui.add(egui::Label::new(said).wrap());
            if def.origin.is_some() && widgets::reset_button(ui).clicked() {
                def.origin = None;
            }
        });
    });
    widgets::row(ui, &topics::ORIGIN_PICKED, |ui| {
        let slot = Slot::ModelOrigin {
            model: def.name.clone(),
        };
        super::model_actions::arm_button(
            ui,
            slot,
            ("Pick a corner…", &topics::ORIGIN_PICKED),
            loaded,
            picks,
            actions,
        );
    });
}

/// A model's origin On its box: the work zero's small top view of the box's
/// nine points, and its heights beside it, the point of the box set lit;
/// a click on either sets the origin there.
fn origin_on_box(ui: &mut egui::Ui, def: &mut ModelDef) {
    use camcraft_job::{Along, OwnOrigin};
    let on_box = match def.origin {
        Some(OwnOrigin::BoxPoint { x, y, z }) => Some((x, y, z)),
        _ => None,
    };
    ui.horizontal_top(|ui| {
        // Under the form's labels, as wide as their column.
        let label = egui::RichText::new(topics::ORIGIN_ON_BOX.title)
            .color(theme::egui_color(theme::text_3()));
        ui.allocate_ui_with_layout(
            egui::vec2(96.0 + theme::SPACE_4, 0.0),
            egui::Layout::left_to_right(egui::Align::Min),
            |ui| {
                ui.set_min_width(96.0 + theme::SPACE_4);
                ui.label(label).help(&topics::ORIGIN_ON_BOX);
            },
        );
        let (mut x, mut y, mut z) = on_box.unwrap_or((Along::Min, Along::Min, Along::Min));
        let mut chose = false;
        if let Some((ax, ay)) =
            super::work_zero::box_grid(ui, on_box.map(|(x, y, _)| (x, y)), &topics::ORIGIN_ON_BOX)
        {
            (x, y, chose) = (ax, ay, true);
        }
        ui.add_space(theme::SPACE_4);
        let mut height = on_box.map(|(.., z)| z);
        let heights = [
            (Some(Along::Max), "Top"),
            (Some(Along::Center), "Middle"),
            (Some(Along::Min), "Bottom"),
        ];
        typed::named("origin.z", || choice::segmented(ui, &mut height, &heights))
            .help(&topics::ORIGIN_ON_BOX);
        if let Some(h) = height.filter(|h| Some(*h) != on_box.map(|(.., z)| z)) {
            (z, chose) = (h, true);
        }
        if chose {
            def.origin = Some(OwnOrigin::BoxPoint { x, y, z });
        }
    });
}

/// A model's measures, seen from above as the job reads its file, in a form
/// of their own under its settings and what is so of it: a row for each,
/// worded as the command line logs them, or a line saying they are being
/// worked out.
fn measures_rows(ui: &mut egui::Ui, measures: &ModelMeasures) {
    widgets::section(ui, "Measured from above");
    match measures {
        ModelMeasures::Rows(rows) => form(ui, "model-measures", |ui| {
            for r in rows {
                widgets::row_as(ui, r.label, measure_topic(r.kind), |ui| {
                    ui.add(egui::Label::new(r.value.as_str()).wrap())
                });
            }
        }),
        ModelMeasures::Measuring => {
            ui.horizontal(|ui| {
                ui.spinner();
                hint(ui, "Measuring the model…");
            });
        }
        ModelMeasures::Lost => {
            error(ui, "The model could not be measured.");
        }
    }
}

/// The help of a row of a model's measures about `kind`.
fn measure_topic(kind: camcraft_session::MeasureKind) -> &'static Topic {
    use camcraft_session::MeasureKind as K;
    match kind {
        K::WallCorners => &topics::WALL_CORNER,
        K::SharpWallCorners => &topics::SHARP_CORNERS,
        K::FloorCorners => &topics::FLOOR_CORNERS,
        K::HollowCurve => &topics::HOLLOW_CURVE,
        K::Holes => &topics::HOLES,
        K::Pockets => &topics::POCKET,
        K::LowestPoint => &topics::LOWEST,
        K::Nothing => &topics::NOTHING,
    }
}

/// A model's Rotation, its quarter turns and its Scale: how its file is read,
/// in every layout. The quarter turns are greyed where a formula sets the
/// rotation, which they would fight.
fn turn_rows(
    ui: &mut egui::Ui,
    d: &mut Form<ModelDef>,
    m: Measure,
    def: &mut ModelDef,
    kept: bool,
) {
    d.row(ui, &topics::MODEL_ROTATION, "rotation", |ui| {
        field::narrow(ui, |ui| {
            let axes = ["X ", "Y ", "Z "].into_iter().zip(def.rotation.iter_mut());
            for (k, (axis, v)) in axes.enumerate() {
                ui.add(
                    m.field(v, Quantity::Angle)
                        .within(limits::ROTATION)
                        .prefix(axis)
                        .setting(format!("rotation.{k}")),
                );
            }
        });
    });
    widgets::row(ui, &topics::QUARTER_TURN, |ui| {
        ui.horizontal(|ui| {
            for (axis, about) in [
                ("X", glam::DVec3::X),
                ("Y", glam::DVec3::Y),
                ("Z", glam::DVec3::Z),
            ] {
                let turn = ui
                    .add_enabled_ui(!kept, |ui| {
                        widgets::button(
                            ui,
                            Variant::Secondary,
                            Size::Sm,
                            None,
                            &format!("{axis} +90°"),
                        )
                    })
                    .inner
                    .on_hover_text(format!("Turns the model a quarter turn about {axis}."))
                    .on_disabled_hover_text(
                        "A formula sets the rotation. Clear it to turn the model by quarter turns.",
                    );
                if turn.clicked() {
                    def.rotation = quarter_turn(def.rotation, about);
                }
            }
        });
    });
    d.row(ui, &topics::MODEL_SCALE, "scale", |ui| {
        field::narrow(ui, |ui| {
            ui.add(
                m.field(&mut def.scale, Quantity::Ratio)
                    .within(limits::SCALE)
                    .setting("scale"),
            );
        });
    });
}

/// What is so of a loaded model, read from it: its file's own size, what
/// kind of thing it is, what its numbers were read as, how many bodies its
/// file holds, its volume where it is closed, where its file's zero is on
/// it, and what reading it said. Each costs a look at what loading kept,
/// but the volume, a sum over its triangles kept from frame to frame.
struct About {
    /// Its box's size along X, Y and Z, in millimetres, as the job reads its
    /// file.
    size: Option<glam::DVec3>,
    /// What it is, in plain words.
    kind: String,
    /// What its numbers were read as, and why: not for a box or a shape,
    /// which has no file.
    units: Option<String>,
    /// How many bodies its file holds, where it is the whole of a file of
    /// several.
    bodies: Option<usize>,
    /// Its volume in cubic millimetres, where its surface is closed.
    volume: Option<f64>,
    /// Where its file's zero is on it.
    origin: Option<Origin>,
    /// What reading it warned of. Its notes, what reading it did (faces
    /// meshed, time taken), are for the job's log, not the panel.
    warnings: Vec<String>,
    /// A box or a shape made in the job: its sizes are set above.
    made: bool,
}

/// The label and help of a shape's size `key`, as its panel shows it.
fn shape_size(key: &str) -> (&'static str, &'static Topic) {
    match key {
        "diameter" => ("Diameter", &topics::DIAMETER),
        "outer" => ("Outer diameter", &topics::OUTER),
        "inner" => ("Inner diameter", &topics::INNER),
        "bottom" => ("Bottom diameter", &topics::BOTTOM),
        "top" => ("Top diameter", &topics::TOP),
        "length" => ("Length", &topics::LENGTH),
        "width" => ("Width", &topics::WIDTH),
        _ => ("Height", &topics::HEIGHT),
    }
}

/// Where a model's file has its zero, against the model's box.
enum Origin {
    /// At the box's corner of least X, Y and Z.
    Corner,
    /// At the box's middle.
    Middle,
    /// At the middle of its bottom.
    Bottom,
    /// At the middle of its top.
    Top,
    /// Elsewhere: the box's corner of least X, Y and Z, in millimetres.
    Elsewhere(glam::DVec3),
}

impl About {
    fn of(
        ui: &egui::Ui,
        (model, bounds): (&std::sync::Arc<camcraft_session::Model>, Aabb),
        def: &ModelDef,
    ) -> Self {
        // The model as the job uses it, as loaded, and its box as it is
        // drawn: never its file's body, which a model's own turn or scale
        // may change.
        let mesh = model.mesh();
        // Whether it is closed, every edge between two faces with no open
        // boundary, and what it then holds: worked out once for the model,
        // and kept from frame to frame.
        let id = egui::Id::new(("model volume", std::sync::Arc::as_ptr(model), mesh.len()));
        let (closed, held) = ui
            .data(|d| d.get_temp::<(bool, f64)>(id))
            .unwrap_or_else(|| {
                let edges = model.body.topology().edges();
                let closed = edges.iter().all(|e| e.faces.len() >= 2);
                let held = if closed { enclosed(mesh) } else { 0.0 };
                ui.data_mut(|d| d.insert_temp(id, (closed, held)));
                (closed, held)
            });
        let made = def.is_made();
        let kind = if made {
            format!(
                "a {} made in this job",
                def.shape.map_or("box", |s| s.kind())
            )
        } else if is_stl(&def.path) {
            format!(
                "a mesh of {} triangles, from an STL file",
                crate::playback::thousands(mesh.len())
            )
        } else {
            let what = if closed { "solid" } else { "surface" };
            match (def.body, model.bodies.len()) {
                (None, n) if n > 1 => format!("{n} exact {what}s, from a STEP file"),
                _ => format!("an exact {what}, from a STEP file"),
            }
        };
        let bodies = (def.body.is_none() && model.bodies.len() > 1).then_some(model.bodies.len());
        let volume = closed.then_some(held);

        Self {
            size: Some(bounds.extent()),
            kind,
            units: (!made).then(|| model.units.clone()),
            bodies,
            volume,
            origin: Some(Origin::of(bounds.min, bounds.max)),
            warnings: model.warnings.clone(),
            made,
        }
    }

    /// Its rows in a [`form`], each a label and what is so.
    fn rows(&self, ui: &mut egui::Ui, m: Measure) {
        if let (Some(size), false) = (self.size, self.made) {
            for (axis, v) in ["Size X", "Size Y", "Size Z"]
                .into_iter()
                .zip(size.to_array())
            {
                widgets::row_as(ui, axis, &topics::SIZE, |ui| ui.label(m.length(v, 3)));
            }
        }
        widgets::row(ui, &topics::KIND, |ui| ui.label(&self.kind));
        if let Some(units) = &self.units {
            widgets::row(ui, &topics::READ_AS, |ui| ui.label(units));
        }
        if let Some(n) = self.bodies {
            widgets::row(ui, &topics::BODIES, |ui| ui.label(n.to_string()));
        }
        if let Some(v) = self.volume {
            widgets::row(ui, &topics::VOLUME, |ui| ui.label(m.volume(v)));
        }
    }

    /// What reading it warned of, under the table, in a warning's colour.
    fn said(&self, ui: &mut egui::Ui) {
        if self.warnings.is_empty() {
            return;
        }
        ui.add_space(theme::SPACE_2);
        for w in &self.warnings {
            ui.add(
                egui::Label::new(egui::RichText::new(w).color(widgets::Level::Warn.color())).wrap(),
            );
        }
    }
}

impl Origin {
    /// Where the zero is on a box from `min` to `max`.
    fn of(min: glam::DVec3, max: glam::DVec3) -> Self {
        // Near enough: a thousandth of a millimetre, or a millionth of it.
        let near = |v: f64| v.abs() <= 1e-3_f64.max(1e-6 * (max - min).max_element());
        let mid = (min + max) / 2.0;
        let all = |p: glam::DVec3| near(p.x) && near(p.y) && near(p.z);
        if all(min) {
            Origin::Corner
        } else if all(mid) {
            Origin::Middle
        } else if near(mid.x) && near(mid.y) && near(min.z) {
            Origin::Bottom
        } else if near(mid.x) && near(mid.y) && near(max.z) {
            Origin::Top
        } else {
            Origin::Elsewhere(min)
        }
    }

    fn said(&self, m: Measure) -> String {
        match self {
            Origin::Corner => "at its corner of least X, Y and Z".into(),
            Origin::Middle => "at its middle".into(),
            Origin::Bottom => "at the middle of its bottom".into(),
            Origin::Top => "at the middle of its top".into(),
            Origin::Elsewhere(min) => format!(
                "off it: its least corner at {}, {}, {}",
                m.number(min.x, 3),
                m.number(min.y, 3),
                m.length(min.z, 3)
            ),
        }
    }
}

/// The volume a closed mesh encloses, in cubic millimetres: the sum of the
/// tetrahedra each triangle makes with the origin.
fn enclosed(mesh: &camcraft_geom::mesh::TriMesh) -> f64 {
    let sum: f64 = (0..mesh.len())
        .filter_map(|i| mesh.triangle(i))
        .map(|[a, b, c]| a.dot(b.cross(c)))
        .sum();
    (sum / 6.0).abs()
}

/// Where a model is used: the layouts that place it, and the setups that
/// cut one of them.
struct Used {
    layouts: Vec<String>,
    setups: Vec<String>,
}

impl Used {
    fn of(doc: &Document, name: &str) -> Self {
        let layouts: Vec<String> = doc
            .job
            .layouts
            .iter()
            .filter(|l| l.holds(name))
            .map(|l| l.name.clone())
            .collect();
        let setups = doc
            .job
            .setups
            .iter()
            .filter(|s| layouts.iter().any(|l| s.holds(l)))
            .map(|s| s.name.clone())
            .collect();
        Self { layouts, setups }
    }

    /// Its rows in a [`form`]: none where nothing places it, which is said
    /// under the form instead.
    fn rows(&self, ui: &mut egui::Ui) {
        if !self.layouts.is_empty() {
            widgets::row(ui, &topics::LAYOUTS, |ui| {
                ui.add(egui::Label::new(self.layouts.join(", ")).wrap())
            });
        }
        if !self.setups.is_empty() {
            widgets::row(ui, &topics::SETUPS, |ui| {
                ui.add(egui::Label::new(self.setups.join(", ")).wrap())
            });
        }
    }
}

/// What is said of a model or a part as it loads: its size, triangles and
/// units once loaded, or that it is loading, or why it failed.
fn loaded_line(ui: &mut egui::Ui, m: Measure, slot: Option<&ModelSlot>) {
    match slot {
        Some(ModelSlot::Ready(_, model, _)) => {
            ui.label(
                widgets::mono(
                    format!(
                        "{} · {} triangles · {}",
                        size_text(m, model.bounds.extent(), 1),
                        model.mesh().len(),
                        model.units
                    ),
                    theme::TEXT_SM,
                )
                .color(theme::egui_color(theme::text_2())),
            );
        }
        Some(ModelSlot::Loading(_)) => {
            ui.horizontal(|ui| {
                ui.spinner();
                hint(ui, "loading");
            });
        }
        Some(ModelSlot::Failed { why, .. }) => {
            error(ui, why);
        }
        None => {
            hint(ui, "not loaded");
        }
    }
}

/// Layout `layout`'s part at `i` in its list's panel: where the layout
/// places it, its copies and turns where a sheet lays it, turning a face of
/// it up or down, another of it, and which setups machine it. Its name is
/// its model's: renamed here, the model is.
pub(super) fn part(
    ui: &mut egui::Ui,
    doc: &mut Document,
    m: Measure,
    (layout, i): (&str, usize),
    picks: ViewPicks<'_>,
    actions: &mut Vec<PropAction>,
) {
    let Some((model, label)) = doc
        .job
        .layout(layout)
        .and_then(|l| Some((l.parts.get(i)?.model.clone(), doc.part_name(layout, i)?)))
    else {
        doc.select(match doc.job.layout(layout) {
            Some(_) => Selection::Layout(layout.to_string()),
            None => Selection::Layouts,
        });
        return;
    };
    let model = model.as_str();
    let what = Selection::Part(layout.to_string(), i);
    if header(
        ui,
        "Model",
        ui.id().with(("part", layout, i)),
        model,
        (doc, what),
    ) {
        return;
    }
    hint(
        ui,
        &format!(
            "Model '{label}' in layout '{layout}'. Moving, turning or scaling it here changes this layout only, not the model's file or other layouts."
        ),
    );
    if let Some(already) = doc
        .job
        .models
        .iter()
        .find(|d| d.name == model)
        .and_then(already_turned)
    {
        ui.add_space(theme::SPACE_2);
        hint(
            ui,
            &format!(
                "This model is already {already}. What you set here is added to that, in this layout only."
            ),
        );
    }
    ui.add_space(theme::SPACE_3);
    let of = ExpressionOf::Part {
        layout: layout.to_string(),
        index: i,
        model: model.to_string(),
    };
    let formulas = doc
        .job
        .layout(layout)
        .and_then(|l| l.parts.get(i))
        .map(|p| camcraft_ui::formulas::of(&doc.job, doc.faults_of(&of), p, None, m));
    let sheet_turns = doc
        .job
        .layout(layout)
        .and_then(|l| l.parts.get(i)?.sheet.as_deref().and_then(|s| l.stock(s)))
        .and_then(|s| match &s.spec {
            camcraft_job::StockSpec::Arranged(a) => Some(a.rotation),
            _ => None,
        });
    let unit = doc.job.unit;
    if let (Some(p), Some(formulas)) = (
        doc.job.layout_mut(layout).and_then(|l| l.parts.get_mut(i)),
        formulas,
    ) {
        let sheet = p.sheet.clone();
        if let Some(sheet) = &sheet {
            on_sheet(ui, m, p, (sheet, sheet_turns), formulas.clone());
            ui.add_space(theme::SPACE_3);
        }
        let (t, kept) = (&mut p.transform, &mut p.expressions);
        transform(
            ui,
            m,
            ((layout, &label), sheet.as_deref()),
            (t, kept),
            formulas.clone(),
        );
        if sheet.is_none() {
            ui.add_space(theme::SPACE_3);
            repeat(ui, (m, unit), p, formulas);
        }
    }
    ui.add_space(theme::SPACE_3);
    let slot = doc
        .job
        .layout(layout)
        .and_then(|l| l.parts.get(i))
        .and_then(|p| doc.part_slot(layout, i, p));
    loaded_line(ui, m, slot);
    ui.add_space(theme::SPACE_2);
    super::model_actions::faces(ui, doc, (layout, i, model), picks, actions);
    ui.add_space(theme::SPACE_2);
    if widgets::button(
        ui,
        Variant::Secondary,
        Size::Sm,
        Some(Icon::Copy),
        "Duplicate",
    )
    .on_hover_text("adds another of this model to the layout, beside the others")
    .clicked()
    {
        let model = model.to_string();
        if doc.duplicate_part(layout, i).is_none() {
            doc.note(
                crate::document::Level::Warn,
                format!(
                    "Model '{model}' was not duplicated: the layout's models are still being \
                     placed, so there is nowhere known to put it clear of them yet."
                ),
            );
        }
        return;
    }
    ui.add_space(theme::SPACE_2);
    if widgets::button(
        ui,
        Variant::Secondary,
        Size::Sm,
        Some(Icon::Trash),
        "Take out of layout",
    )
    .on_hover_text("the model stays in the job, and in any other layout that has it")
    .clicked()
    {
        doc.remove_part(layout, i);
        return;
    }
    ui.add_space(theme::SPACE_2);
    used_by(
        ui,
        doc,
        |s| {
            s.holds(layout)
                && doc
                    .job
                    .layout(layout)
                    .is_some_and(|l| s.machined(l).contains(&model))
        },
        "No setup machines it.",
        "Machined by",
    );
}

/// How model `def` reads its file, where it does not read it as drawn:
/// "turned 90° about X and scaled 2×".
#[allow(clippy::float_cmp)]
fn already_turned(def: &ModelDef) -> Option<String> {
    let number = |v: f64| {
        let s = format!("{v:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    let turns: Vec<String> = ["X", "Y", "Z"]
        .into_iter()
        .zip(def.rotation)
        .filter(|(_, a)| *a != 0.0)
        .map(|(axis, a)| format!("{}° about {axis}", number(a)))
        .collect();
    let turned = match turns.as_slice() {
        [] => None,
        [one] => Some(format!("turned {one}")),
        [first @ .., last] => Some(format!("turned {} and {last}", first.join(", "))),
    };
    let scaled = (def.scale != 1.0).then(|| format!("scaled {}×", number(def.scale)));
    match (turned, scaled) {
        // A list of turns ends in "and" already: a comma keeps the scale apart.
        (Some(t), Some(s)) if turns.len() > 1 => Some(format!("{t}, and {s}")),
        (Some(t), Some(s)) => Some(format!("{t} and {s}")),
        (t, s) => t.or(s),
    }
}

/// `rotation`, turns about X, then Y, then Z, in degrees, then a quarter turn
/// more about `about`, the axis as the model now stands: the same three
/// turns that come to that, each from -180° to 180°, to a millionth of a
/// degree, so four quarter turns come back to where they started.
pub(super) fn quarter_turn(rotation: [f64; 3], about: glam::DVec3) -> [f64; 3] {
    use glam::{DQuat, EulerRot};
    let [x, y, z] = rotation.map(f64::to_radians);
    let now = DQuat::from_euler(EulerRot::ZYX, z, y, x);
    let turned = DQuat::from_axis_angle(about, std::f64::consts::FRAC_PI_2) * now;
    let (z, y, x) = turned.to_euler(EulerRot::ZYX);
    [x, y, z].map(|a| {
        let d = (a.to_degrees() * 1e6).round() / 1e6;
        // -180° is 180°, and -0° is 0°.
        if d <= -180.0 { d + 360.0 } else { d + 0.0 }
    })
}

/// What sheet `sheet` asks of part `p`, which it lays: how many copies, and
/// the turns they may take, the sheet's, `turns`, or the part's own.
fn on_sheet(
    ui: &mut egui::Ui,
    m: Measure,
    p: &mut LayoutPart,
    (sheet, turns): (&str, Option<camcraft_job::Rotation>),
    formulas: camcraft_ui::formulas::Formulas,
) {
    ui.label(widgets::section_label(&format!("On sheet {sheet}")));
    ui.add_space(theme::SPACE_2);
    let def = LayoutPart {
        copies: 1,
        turns: None,
        ..p.clone()
    };
    let mut d = Form::of(&*p, &def).formulas(formulas);
    form(ui, "on-sheet", |ui| {
        d.row(
            ui,
            &camcraft_ui::help::topics::stock::COPIES,
            "copies",
            |ui| {
                let unit = if p.copies == 1 { "copy" } else { "copies" };
                ui.add(
                    m.field(&mut p.copies, Quantity::Count)
                        .within(camcraft_job::limits::stock::COPIES)
                        .unit(unit),
                );
            },
        );
        d.row(
            ui,
            &camcraft_ui::help::topics::stock::GRAIN,
            "turns",
            |ui| {
                super::sheet::turns_choice(ui, "part-turns", &mut p.turns, turns);
            },
        );
        if let Some(camcraft_job::Rotation::Step(step)) = &mut p.turns {
            d.row(
                ui,
                &camcraft_ui::help::topics::stock::GRAIN_STEP,
                "turns.step",
                |ui| {
                    ui.add(super::sheet::step_field(m, step));
                },
            );
        }
    });
    d.apply(p);
}

/// How part `p`, off a sheet, is repeated in a row or a grid: its copies
/// across and down, and, where there is more than one, the gap between them
/// ([decision 0114]). One copy each way is a part as the file leaves it, its
/// gap the file's; given more, the gap starts at the starting table's for
/// the job's `unit`, 0.5 in in a job in inches ([decision 0113]), which the
/// panel shows as not changed and Reset goes back to.
///
/// [decision 0113]: ../../../../docs/decisions/0113-round-inch-starts.md
/// [decision 0114]: ../../../../docs/decisions/0114-a-model-in-a-layout-more-than-once.md
fn repeat(
    ui: &mut egui::Ui,
    (m, unit): (Measure, LengthUnit),
    p: &mut LayoutPart,
    formulas: camcraft_ui::formulas::Formulas,
) {
    use camcraft_job::{limits, starting};
    ui.label(widgets::section_label("Repeat"));
    ui.add_space(theme::SPACE_2);
    let start = Repeat {
        gap: starting::REPEAT_GAP.of(unit),
        ..Repeat::default()
    };
    let was_one = p.repeat.count() <= 1;
    let (r, kept) = (&mut p.repeat, &mut p.expressions);
    let mut d = Form::of(&*r, &start).formulas_kept(formulas, kept, "repeat.");
    form(ui, "repeat", |ui| {
        d.row(ui, &topics::ACROSS, "across", |ui| {
            ui.add(
                m.field(&mut r.across, Quantity::Count)
                    .within(limits::stock::COPIES),
            );
        });
        d.row(ui, &topics::DOWN, "down", |ui| {
            ui.add(
                m.field(&mut r.down, Quantity::Count)
                    .within(limits::stock::COPIES),
            );
        });
        if r.count() > 1 {
            d.row(ui, &topics::GAP, "gap", |ui| {
                ui.add(
                    m.field(&mut r.gap, Quantity::Length)
                        .within(limits::part::GAP),
                );
            });
        }
    });
    d.apply_kept(r, kept);
    // Back to one copy, the part is as a file leaves it out; given more,
    // its gap starts at the unit's.
    if !kept.contains_key("repeat.gap") {
        match (was_one, r.count() <= 1) {
            (false, true) => r.gap = Repeat::default().gap,
            (true, false) => r.gap = start.gap,
            _ => {}
        }
    }
}

/// Where layout `layout`'s part of model `name` sits: its position, its
/// rotation about the layout's X, then Y, then Z, and its scale, uniform
/// unless unlocked. On a sheet, `sheet`, the sheet places it: its rotation and
/// scale say which face is up, and it has no position to give. Its numbers may
/// keep formulas, the part's, `kept`, each at `transform.` and its place.
fn transform(
    ui: &mut egui::Ui,
    m: Measure,
    (name, sheet): ((&str, &str), Option<&str>),
    (t, kept): (&mut Transform, &mut BTreeMap<String, String>),
    formulas: camcraft_ui::formulas::Formulas,
) {
    ui.horizontal(|ui| {
        ui.label(widgets::section_label("Transform"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let moved =
                *t != Transform::default() || kept.keys().any(|k| k.starts_with("transform."));
            let reset = ui.add_enabled(
                moved,
                egui::Button::new(widgets::hint_text("reset")).frame(false),
            );
            if reset.on_hover_text("back where its file puts it").clicked() {
                *t = Transform::default();
                kept.retain(|k, _| !k.starts_with("transform."));
            }
        });
    });
    let id = ui.id().with(("uniform-scale", name));
    let even = t.scale.iter().all(|&s| s.to_bits() == t.scale[0].to_bits());
    // Uneven, as an undo may make it, is never shown as one number.
    let mut uniform = even && ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(true);
    // Where its file puts it is where it is unless moved.
    let mut d = Form::of(&*t, &Transform::default()).formulas_kept(formulas, kept, "transform.");
    form(ui, "transform", |ui| {
        d.row(ui, &topics::POSITION, "position", |ui| match sheet {
            Some(sheet) => {
                hint(ui, &format!("placed by sheet '{sheet}'"));
            }
            None => field::narrow(ui, |ui| {
                let axes = ["X ", "Y ", "Z "].into_iter().zip(t.position.iter_mut());
                for (k, (axis, v)) in axes.enumerate() {
                    ui.add(
                        m.field(v, Quantity::Length)
                            .within(limits::POSITION)
                            .prefix(axis)
                            .setting(format!("position.{k}")),
                    );
                }
            }),
        });
        d.row(ui, &topics::ROTATION, "rotation", |ui| {
            field::narrow(ui, |ui| {
                let axes = ["X ", "Y ", "Z "].into_iter().zip(t.rotation.iter_mut());
                for (k, (axis, v)) in axes.enumerate() {
                    ui.add(
                        m.field(v, Quantity::Angle)
                            .within(limits::ROTATION)
                            .prefix(axis)
                            .setting(format!("rotation.{k}")),
                    );
                }
            });
        });
        d.row(ui, &topics::SCALE, "scale", |ui| {
            // Kept even, one field and one formula for all three.
            let scale = |v: &mut f64, prefix: &str, setting: &str, ui: &mut egui::Ui| {
                field::narrow(ui, |ui| {
                    ui.add(
                        m.field(v, Quantity::Ratio)
                            .within(limits::SCALE)
                            .prefix(prefix)
                            .setting(setting),
                    )
                    .changed()
                })
            };
            if uniform {
                let mut s = t.scale[0];
                if scale(&mut s, "", "scale.0,scale.1,scale.2", ui) {
                    t.scale = [s; 3];
                }
            } else {
                let axes = ["X ", "Y ", "Z "].into_iter().zip(t.scale.iter_mut());
                for (k, (axis, v)) in axes.enumerate() {
                    scale(v, axis, &format!("scale.{k}"), ui);
                }
            }
            if choice::toggle(ui, &mut uniform, "uniform")
                .help(&topics::UNIFORM)
                .changed()
            {
                ui.data_mut(|d| d.insert_temp(id, uniform));
                if uniform {
                    t.scale = [t.scale[0]; 3];
                }
            }
        });
    });
    d.apply_kept(t, kept);
}

/// Which setups use a part or stock, those `uses` holds for: "`some` A, B.", or
/// `none` when no setup does.
pub(super) fn used_by(
    ui: &mut egui::Ui,
    doc: &Document,
    uses: impl Fn(&Setup) -> bool,
    none: &str,
    some: &str,
) {
    let users: Vec<&str> = doc
        .job
        .setups
        .iter()
        .filter(|s| uses(s))
        .map(|s| s.name.as_str())
        .collect();
    if users.is_empty() {
        hint(ui, none);
    } else {
        hint(ui, &format!("{some} {}.", users.join(", ")));
    }
}

/// A box's size as it is read, X by Y by Z with the unit said once, to
/// `decimals` in millimetres: `171.83 × 118.62 × 44.45 mm`.
pub(crate) fn size_text(m: Measure, size: glam::DVec3, decimals: usize) -> String {
    format!(
        "{} × {} × {}",
        m.number(size.x, decimals),
        m.number(size.y, decimals),
        m.length(size.z, decimals)
    )
}

/// Each loaded part of layout `layout`'s own size, as its rotation and scale
/// place it: one copy's, however many a sheet lays.
pub(super) fn model_sizes(doc: &Document, layout: &str) -> Vec<(String, glam::DVec3)> {
    let bodies = doc.bodies_of(layout);
    let Some(l) = doc.job.layout(layout) else {
        return Vec::new();
    };
    l.parts
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let size = bodies
                .part(layout, i, &p.model)?
                .body
                .mesh()
                .bounds()?
                .extent();
            Some((p.model.clone(), size))
        })
        .collect()
}

/// The box around every copy of every loaded part of layout `layout`, in
/// model coordinates.
pub(super) fn all_model_bounds(doc: &Document, layout: &str) -> Option<camcraft_geom::mesh::Aabb> {
    let bodies = doc.bodies_of(layout);
    doc.job
        .layout(layout)?
        .parts
        .iter()
        .enumerate()
        .filter_map(|(i, p)| bodies.part(layout, i, &p.model)?.bounds())
        .reduce(|a, b| a.union(&b))
}

#[cfg(test)]
mod tests;
