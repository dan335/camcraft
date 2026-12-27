//! A setup's fixtures, on its Fixtures tab: a card
//! each, its name, its shape and size, where it stands against the stock and
//! how high, and its clearance; a way to add a box, a round post or one of
//! the job's models, and to copy or remove each ([decision 0080]).
//!
//! The card under the pointer, or holding the field being edited, is lit in
//! the view; else the fixture selected in the tree, whose card is brought
//! into sight when it is selected.
//!
//! [decision 0080]: ../../../../docs/decisions/0080-fixtures.md

use camcraft_job::limits::fixture as limits;
use camcraft_job::quantity::Quantity;
use camcraft_job::{FixtureDef, FixturePlace, FixtureShape, starting};
use eframe::egui;

use super::operation::heights::height_field;
use super::{PropAction, ViewPicks, renamed};
use crate::document::{Document, ModelsFor, NewFixture, checked_name, fixture_default};
use camcraft_ui::help::topics::fixtures as topics;
use camcraft_ui::help::{Help, Topic};
use crate::picking::slots::Slot;
use camcraft_ui::field;
use camcraft_ui::field::choice;
use camcraft_ui::form::Form;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::typed;
use camcraft_ui::widgets::{self, Icon, Size, Variant, form, hint};

/// How wide the choice of where a fixture stands along an axis is.
const PLACE_WIDTH: f32 = 116.0;

/// An axis a box or a post is placed along, said as its sides are.
struct Axis {
    letter: &'static str,
    low: &'static str,
    high: &'static str,
    low_hint: &'static str,
    high_hint: &'static str,
    topic: &'static Topic,
}

const X: Axis = Axis {
    letter: "X",
    low: "from left",
    high: "from right",
    low_hint: "Its middle this far out past the stock's left side (−X)",
    high_hint: "Its middle this far out past the stock's right side (+X)",
    topic: &topics::WHERE_X,
};

const Y: Axis = Axis {
    letter: "Y",
    low: "from front",
    high: "from back",
    low_hint: "Its middle this far out past the stock's front (−Y)",
    high_hint: "Its middle this far out past the stock's back (+Y)",
    topic: &topics::WHERE_Y,
};

/// What the Add popup, or the tree's Fixtures +, adds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FixtureAdd {
    /// A new box, cylinder or one of the job's models.
    New(NewFixture),
    /// Models from files, chosen in the file dialog, each made a fixture.
    FromFile,
}

/// What a card asks for, done once the list is drawn.
enum Asked {
    Add(NewFixture),
    /// Model files to choose, each to be a fixture.
    FromFile,
    Duplicate(String),
    Remove(String),
    Rename(String, String),
}

/// Setup `setup`'s fixtures, edited, `chosen` the one selected in the tree;
/// `why_not` says why none can be placed by picking, where none can. The
/// fixture to light in the view, if any.
pub(super) fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    m: Measure,
    (setup, chosen): (&str, Option<&str>),
    (picks, why_not): (ViewPicks<'_>, Option<&str>),
    actions: &mut Vec<PropAction>,
) -> Option<String> {
    // The models a fixture may be, each tried as one: worked out only where
    // a list of them is shown, a model fixture's card or the Add popup.
    let has_model = doc.setup(setup).is_some_and(|s| {
        s.fixtures
            .iter()
            .any(|f| matches!(f.shape, FixtureShape::Model { .. }))
    });
    let models = if has_model {
        doc.fixture_models(setup)
    } else {
        Vec::new()
    };
    let mut asked = None;
    let mut lit = None;
    let id = ui.id().with(("fixtures", setup));
    ui.horizontal(|ui| {
        ui.label(widgets::section_label(topics::FIXTURES.title))
            .help(&topics::FIXTURES);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let button = widgets::button(ui, Variant::Ghost, Size::Sm, Some(Icon::Plus), "Add");
            egui::Popup::from_toggle_button_response(&button)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .align(egui::RectAlign::BOTTOM_END)
                .width(220.0)
                .show(|ui| {
                    let offered = if has_model {
                        models.clone()
                    } else {
                        doc.fixture_models(setup)
                    };
                    match add_list(ui, m, &offered) {
                        Some(FixtureAdd::New(new)) => {
                            asked = Some(Asked::Add(new));
                            ui.close();
                        }
                        Some(FixtureAdd::FromFile) => {
                            asked = Some(Asked::FromFile);
                            ui.close();
                        }
                        None => {}
                    }
                });
        });
    });
    let s = doc.setup_mut(setup)?;
    ui.add_space(theme::SPACE_2);
    if s.fixtures.is_empty() {
        hint(
            ui,
            "No fixtures yet. Add the clamps, screws and vises that hold the stock, to see them beside the part.",
        );
    }
    let focused = ui
        .ctx()
        .memory(|mem| mem.focused())
        .or_else(|| ui.ctx().dragged_id());
    let inside = focused
        .and_then(|f| ui.ctx().read_response(f))
        .map(|r| r.rect);
    let names: Vec<String> = s.fixtures.iter().map(|f| f.name.clone()).collect();
    // The fixture selected in the tree, its card brought into sight the
    // frame it is selected, and lit while no other is.
    let seen = egui::Id::new("fixture-brought-into-sight");
    let brought = chosen.map(|c| format!("{setup}/{c}"));
    let in_sight = ui.data(|d| d.get_temp::<Option<String>>(seen)).flatten() == brought;
    if !in_sight && brought.is_none() {
        ui.data_mut(|d| d.insert_temp(seen, brought.clone()));
    }
    let mut chosen_lit = None;
    for (i, f) in s.fixtures.iter_mut().enumerate() {
        if i > 0 {
            ui.add_space(theme::SPACE_3);
        }
        let name = f.name.clone();
        // Each card under an id of its own: two cards' fields edit settings
        // of the same names, and fields in one ui of one name are one field.
        let card = ui.scope_builder(egui::UiBuilder::new().id_salt(("fixture", i)), |ui| {
            card(
                ui,
                id.with(i),
                m,
                f,
                &models,
                (setup, picks, why_not, &names),
                actions,
            )
        });
        if let Some(a) = card.inner {
            asked = Some(a);
        }
        let rect = card.response.rect;
        if ui.rect_contains_pointer(rect) || inside.is_some_and(|r| rect.contains_rect(r)) {
            lit = Some(name);
        } else if chosen == Some(name.as_str()) {
            chosen_lit = Some(name);
        }
        if chosen == Some(f.name.as_str()) && !in_sight {
            card.response.scroll_to_me(Some(egui::Align::Min));
            ui.data_mut(|d| d.insert_temp(seen, brought.clone()));
        }
    }
    if lit.is_none() {
        lit = chosen_lit;
    }
    match asked {
        Some(Asked::Add(new)) => {
            doc.add_fixture(setup, &new);
        }
        Some(Asked::FromFile) => {
            actions.push(PropAction::AddModels(ModelsFor::Fixtures(
                setup.to_string(),
            )));
        }
        Some(Asked::Duplicate(name)) => {
            doc.duplicate_fixture(setup, &name);
        }
        Some(Asked::Remove(name)) => {
            doc.remove_fixture(setup, &name);
            lit = None;
        }
        Some(Asked::Rename(from, to)) => {
            let r = doc.rename_fixture(setup, &from, &to);
            renamed(doc, r);
        }
        None => {}
    }
    lit
}

/// The Add popup's list for setup `setup`, as the tree's Fixtures group
/// offers it: the one clicked.
pub(crate) fn add_menu(
    ui: &mut egui::Ui,
    doc: &Document,
    m: Measure,
    setup: &str,
) -> Option<FixtureAdd> {
    add_list(ui, m, &doc.fixture_models(setup))
}

/// What the Add popup says of a new box and a new cylinder, their sizes in
/// `m`, as a job in its unit starts them.
fn new_hovers(m: Measure) -> [String; 2] {
    let unit = m.length_unit();
    let [x, y] = starting::CLAMP_BOX.of(unit).map(|l| m.length_trimmed(l));
    let above = m.length_trimmed(starting::CLAMP_ABOVE.of(unit));
    [
        format!("A hold-down clamp, {x} by {y}, {above} over the stock"),
        format!(
            "A round post, {} across, {above} over the stock",
            m.length_trimmed(starting::CLAMP_ROUND.of(unit))
        ),
    ]
}

/// The Add popup: a box, a round post, one of `models`, sizes in `m`, or a
/// model from a file. The one clicked.
fn add_list(ui: &mut egui::Ui, m: Measure, models: &[String]) -> Option<FixtureAdd> {
    let mut picked = None;
    let item = |ui: &mut egui::Ui, text: &str, why: &str| {
        ui.add(egui::Button::new(text).frame(false))
            .on_hover_text(why)
            .clicked()
    };
    let [box_hover, cylinder_hover] = new_hovers(m);
    if item(ui, "Box", &box_hover) {
        picked = Some(FixtureAdd::New(NewFixture::Box));
    }
    if item(ui, "Cylinder", &cylinder_hover) {
        picked = Some(FixtureAdd::New(NewFixture::Cylinder));
    }
    ui.separator();
    ui.label(widgets::hint_text("From a model"));
    if models.is_empty() {
        hint(
            ui,
            "None of the job's models can be a fixture yet. Choose a model file below instead.",
        );
    }
    for model in models {
        if item(ui, model, "Where the model's position puts it") {
            picked = Some(FixtureAdd::New(NewFixture::Model(model.clone())));
        }
    }
    if item(
        ui,
        "Model from a file…",
        "Adds a model file to the job, and makes it a fixture of this setup where the file puts it",
    ) {
        picked = Some(FixtureAdd::FromFile);
    }
    picked
}

/// One fixture's card: what it asks for, if anything.
fn card(
    ui: &mut egui::Ui,
    id: egui::Id,
    m: Measure,
    f: &mut FixtureDef,
    models: &[String],
    (setup, picks, why_not, names): (&str, ViewPicks<'_>, Option<&str>, &[String]),
    actions: &mut Vec<PropAction>,
) -> Option<Asked> {
    let mut asked = None;
    let kind = match f.shape {
        FixtureShape::Box { .. } => "Box",
        FixtureShape::Cylinder { .. } => "Cylinder",
        FixtureShape::Model { .. } => "Model",
    };
    let def = fixture_default(f, m.length_unit());
    let mut d =
        Form::of(&*f, &def).keeps_none("a fixture is one of a list, which keeps no formula");
    let name = f.name.clone();
    let mut header = None;
    widgets::card(
        ui,
        Some(kind),
        |ui| {
            if widgets::icon_button(ui, Icon::Trash, "Delete").clicked() {
                header = Some(Asked::Remove(name.clone()));
            }
            if widgets::icon_button(ui, Icon::Copy, "Duplicate").clicked() {
                header = Some(Asked::Duplicate(name.clone()));
            }
        },
        |ui| {
            form(ui, id.with("form"), |ui| {
                // A name another of the setup's fixtures has, or none, is
                // refused in the field, which says why.
                widgets::row(ui, &topics::NAME, |ui| {
                    let name_field = field::checked(&name, |to| {
                        let others = names.iter().map(String::as_str);
                        let to = checked_name(to, "fixture", others, &name)?;
                        asked = Some(Asked::Rename(name.clone(), to));
                        Ok(())
                    })
                    .id(id.with("name"))
                    .width(160.0);
                    typed::named("name", || ui.add(name_field));
                });
                // A box and a post: their own size, then where they stand and
                // how high, which a model gives itself.
                let placed = match &mut f.shape {
                    FixtureShape::Box {
                        size,
                        angle,
                        x,
                        y,
                        top,
                    } => {
                        d.row(ui, &topics::SIZE, "size", |ui| {
                            field::narrow(ui, |ui| {
                                for (k, (axis, v)) in
                                    ["X", "Y"].into_iter().zip(size.iter_mut()).enumerate()
                                {
                                    ui.add(
                                        m.field(v, Quantity::Length)
                                            .within(limits::SIZE)
                                            .prefix(axis)
                                            .setting(format!("size.{k}")),
                                    );
                                }
                            });
                        });
                        d.row(ui, &topics::ANGLE, "angle", |ui| {
                            ui.add(m.field(angle, Quantity::Angle).within(limits::ANGLE));
                        });
                        Some((x, y, top))
                    }
                    FixtureShape::Cylinder {
                        diameter,
                        x,
                        y,
                        top,
                    } => {
                        d.row(ui, &topics::DIAMETER, "diameter", |ui| {
                            ui.add(m.field(diameter, Quantity::Length).within(limits::DIAMETER));
                        });
                        Some((x, y, top))
                    }
                    FixtureShape::Model { model, transform } => {
                        // The one it is stays on the list, offered or not,
                        // so it reads as what it is.
                        let mut offered = models.to_vec();
                        if !offered.contains(model) {
                            offered.insert(0, model.clone());
                        }
                        widgets::row(ui, &topics::MODEL, |ui| {
                            choice::select(ui, id.with("model"), model, &offered, String::clone);
                        });
                        // Where it stands on the bed: its own, not a part's.
                        for (topic, values, quantity, limit, path) in [
                            (
                                &camcraft_ui::help::topics::model::POSITION,
                                &mut transform.position,
                                Quantity::Length,
                                camcraft_job::limits::model::POSITION,
                                "transform.position",
                            ),
                            (
                                &camcraft_ui::help::topics::model::ROTATION,
                                &mut transform.rotation,
                                Quantity::Angle,
                                camcraft_job::limits::model::ROTATION,
                                "transform.rotation",
                            ),
                        ] {
                            d.row(ui, topic, path, |ui| {
                                field::narrow(ui, |ui| {
                                    let axes =
                                        ["X ", "Y ", "Z "].into_iter().zip(values.iter_mut());
                                    for (k, (axis, v)) in axes.enumerate() {
                                        ui.add(
                                            m.field(v, quantity)
                                                .within(limit)
                                                .prefix(axis)
                                                .setting(format!("{path}.{k}")),
                                        );
                                    }
                                });
                            });
                        }
                        None
                    }
                };
                if let Some((x, y, top)) = placed {
                    place_rows(
                        ui,
                        &mut d,
                        m,
                        (x, y),
                        &name,
                        (setup, picks, why_not),
                        actions,
                    );
                    d.row(ui, &topics::TOP, "top.ref,top.offset", |ui| {
                        let select = format!("{id:?}-top");
                        height_field(
                            ui,
                            m,
                            (&select, ("top.offset", limits::TOP_OFFSET)),
                            top,
                            false,
                        );
                    });
                }
                d.row(ui, &topics::CLEARANCE, "clearance", |ui| {
                    ui.add(
                        m.field(&mut f.clearance, Quantity::Length)
                            .within(limits::CLEARANCE),
                    );
                });
            });
        },
    );
    d.apply(f);
    header.or(asked)
}

/// Where a box or a post stands, a row an axis, and a way to pick it on the
/// stock.
fn place_rows(
    ui: &mut egui::Ui,
    d: &mut Form<FixtureDef>,
    m: Measure,
    (x, y): (&mut FixturePlace, &mut FixturePlace),
    name: &str,
    (setup, picks, why_not): (&str, ViewPicks<'_>, Option<&str>),
    actions: &mut Vec<PropAction>,
) {
    for (axis, place) in [(&X, x), (&Y, y)] {
        d.row(ui, axis.topic, &axis.letter.to_lowercase(), |ui| {
            place_choice(ui, axis, name, place);
            match place {
                FixturePlace::Center {} => {}
                FixturePlace::Min { offset: v } | FixturePlace::Max { offset: v } => {
                    ui.add(m.field(v, Quantity::Length).within(limits::PLACE))
                        .help(&topics::OFFSET);
                }
                FixturePlace::At { coordinate: v } => {
                    ui.add(m.field(v, Quantity::Length).within(limits::PLACE))
                        .help(&topics::COORDINATE);
                }
            }
        });
        // What the offset's sign means, in words, under it.
        if let Some(words) = side_words(place) {
            ui.label("");
            widgets::hint(ui, words).help(&topics::OFFSET);
            ui.end_row();
        }
    }
    ui.label("");
    let slot = Slot::PlaceFixture {
        setup: setup.to_string(),
        fixture: name.to_string(),
    };
    if picks.armed == Some(&slot) {
        if widgets::button(ui, Variant::Primary, Size::Sm, None, "Stop picking")
            .help(&topics::PICK)
            .clicked()
        {
            actions.push(PropAction::Disarm);
        }
    } else {
        let r = ui
            .add_enabled_ui(why_not.is_none(), |ui| {
                widgets::button(
                    ui,
                    Variant::Secondary,
                    Size::Sm,
                    Some(Icon::MousePointerClick),
                    topics::PICK.title,
                )
            })
            .inner;
        let r = match why_not {
            Some(why) => r.on_disabled_hover_text(why),
            None => r.help(&topics::PICK),
        };
        if r.clicked() {
            actions.push(PropAction::Arm(slot));
        }
    }
    ui.end_row();
}

/// Where an offset from a side of the stock puts the fixture's middle, in
/// words: beyond that side, over the stock, or on the side itself. `None`
/// for a place that is not measured from a side.
fn side_words(p: &FixturePlace) -> Option<&'static str> {
    let (FixturePlace::Min { offset } | FixturePlace::Max { offset }) = p else {
        return None;
    };
    Some(if *offset > 0.0 {
        "its middle outside the stock"
    } else if *offset < 0.0 {
        "its middle over the stock"
    } else {
        "its middle on the stock's side"
    })
}

/// Where a box or a post stands along `axis`. A new choice keeps the number
/// already there, so a person switching sides does not lose it.
fn place_choice(ui: &mut egui::Ui, axis: &Axis, name: &str, p: &mut FixturePlace) {
    let at = format!("at {}", axis.letter);
    let text = |p: &FixturePlace| match p {
        FixturePlace::Center {} => "stock's middle",
        FixturePlace::Min { .. } => axis.low,
        FixturePlace::Max { .. } => axis.high,
        FixturePlace::At { .. } => at.as_str(),
    };
    let keep = p.value().unwrap_or(0.0);
    choice::Select::new(("fixture-place", name, axis.letter), text(p))
        .width(PLACE_WIDTH)
        .show(ui, |list| {
            for (choice, why) in [
                (
                    FixturePlace::Center {},
                    "Its middle halfway along the stock",
                ),
                (FixturePlace::Min { offset: keep }, axis.low_hint),
                (FixturePlace::Max { offset: keep }, axis.high_hint),
                (
                    FixturePlace::At { coordinate: keep },
                    "Its middle at this coordinate from the work zero",
                ),
            ] {
                let on = std::mem::discriminant(p) == std::mem::discriminant(&choice);
                if list.option_said(on, text(&choice), why) {
                    *p = choice;
                }
            }
        })
        .help(axis.topic);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Add popup gives a new box's and cylinder's sizes in the units the
    /// app shows, from the sizes they are made at: round inches in inches.
    #[test]
    fn a_new_fixtures_size_is_said_in_the_apps_units() {
        assert_eq!(
            new_hovers(Measure::Metric),
            [
                "A hold-down clamp, 50 mm by 25 mm, 25 mm over the stock",
                "A round post, 25 mm across, 25 mm over the stock",
            ]
        );
        assert_eq!(
            new_hovers(Measure::Imperial),
            [
                "A hold-down clamp, 2 in by 1 in, 1 in over the stock",
                "A round post, 1 in across, 1 in over the stock",
            ]
        );
    }
}
