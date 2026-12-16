//! The fields of one tool, drawn and edited, as the tool manager edits the
//! library's tools; and the surface speed and chip load rows an operation's
//! panel shares with it.
//!
//! The fields are on tabs, so each shows a
//! short form rather than one long scroll. A tab with a field in error carries a
//! red dot, so a problem out of sight is still seen.

use camcraft_core::cutter::cutting;
use camcraft_core::job::entries::Range;
use camcraft_core::job::limits::{self as job_limits, tool as limits};
use camcraft_core::job::quantity::Quantity;
use camcraft_core::job::{
    Coating, Coolant, DRILL_POINT, Grade, Holder, HolderSegment, Leave, Machine, Material,
    MaterialKind, Preset, SpindleDirection, StockToLeave, THREAD_PROFILE, ToolFieldError, ToolKind,
    ToolMaterial, ToolSpec, free_preset_name, starting,
};
use camcraft_session::presets::{self, ForMachine};
use eframe::egui;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::help::topics::{feeds, library as lib, passes as pass};
use crate::help::{Help, Topic};
use crate::tools::drawing::kind_name;
use crate::ui::field;
use crate::ui::field::choice;
use crate::ui::form::Form;
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::widgets::{self, Icon, Size, Tab, Variant, form};

/// The fields each tab edits, as the checks name them, to flag a tab with an
/// error on it.
const CUTTER_FIELDS: [&str; 7] = [
    "diameter",
    "corner",
    "angle",
    "tip_diameter",
    "flutes",
    "flute_length",
    "shoulder_length",
];
const HOLDER_FIELDS: [&str; 4] = ["shank_diameter", "stickout", "overall_length", "holder"];

/// What a value left out reads as.
const NOT_SET: &str = "not set";

/// The tabs, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    General,
    Cutter,
    Holder,
    Presets,
    Post,
}

impl Page {
    /// What a tab named by a term is, said first on it: `None` for one whose
    /// name says it.
    fn what(self) -> Option<&'static str> {
        match self {
            Self::General | Self::Cutter => None,
            Self::Holder => Some(
                "The holder grips the tool in the spindle. An ER20 collet chuck is one. \
                 camcraft checks the holder, the shank and how far the tool sticks out, so \
                 that none of them hits the stock or a fixture.",
            ),
            Self::Presets => Some(
                "A preset is a named set of speeds and feeds saved with this tool, for one \
                 stock material. An operation that uses this tool can choose a preset, and \
                 its values are copied into the operation.",
            ),
            Self::Post => Some(
                "These settings go into the NC program for this tool: its tool number, \
                 which way the spindle turns, and the coolant to turn on.",
            ),
        }
    }
}

const PAGES: [Page; 5] = [
    Page::General,
    Page::Cutter,
    Page::Holder,
    Page::Presets,
    Page::Post,
];

/// What a tool's preset is worked out for in the tool library: the material
/// of the open job's stock, in the setup showing, and the machine it is cut
/// on ([`presets::made_in`]). Nothing where no job is open.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorkFor {
    /// The stock's material.
    pub material: Option<Material>,
    /// The machine, by its name in the job, and what it says.
    pub machine: Option<(String, Machine)>,
}

impl WorkFor {
    /// The machine, as [`presets::work_out`] takes it.
    pub fn machine(&self) -> ForMachine<'_> {
        self.machine.as_ref().map(|(n, m)| (n.as_str(), m))
    }

    /// A preset for `tool`, worked out for the stock's metal: none where the
    /// stock is no metal or the tool's preset cannot be worked out.
    pub fn work_out(&self, tool: &ToolSpec) -> Option<presets::WorkedOut> {
        presets::work_out(tool, self.material?, self.machine()).ok()
    }
}

/// Why a tool's settings keep no formula.
const IN_THE_LIBRARY: &str = "a tool is in the library, which has no variables";

/// Every field of the tool, on tabs, edited in place. Lengths and feeds are shown
/// in `m` and kept in millimetres. The tab showing is remembered per `ui` id, so
/// call inside `ui.push_id` when more than one tool may be edited in the same
/// window. The tool's picture is [`crate::tools::drawing::paint_tool`], drawn by the
/// caller. A tool that is not `editable` shows its fields greyed, and its tabs and
/// presets can still be looked through. A preset is worked out for what
/// `work_for` says.
pub fn tool_fields(
    ui: &mut egui::Ui,
    tool: &mut ToolSpec,
    m: Measure,
    editable: bool,
    work_for: &WorkFor,
) {
    let (errors, preset_errors): (Vec<_>, Vec<_>) =
        tool.check().into_iter().partition(|e| e.preset.is_none());
    let flagged = |fields: &[&str]| errors.iter().any(|e| fields.contains(&e.field));

    let tabs = [
        Tab::new("General"),
        Tab::new("Cutter").flagged(flagged(&CUTTER_FIELDS)),
        Tab::new("Holder").flagged(flagged(&HOLDER_FIELDS)),
        Tab::new("Presets")
            .count(tool.presets.len())
            .flagged(flagged(&["rpm"]) || !preset_errors.is_empty()),
        Tab::new("Post"),
    ];
    let page = widgets::remembered_tabs(ui, ui.id().with("tool-page"), &tabs, 1, None);

    let page = PAGES.get(page).copied().unwrap_or(Page::Cutter);
    // What a new tool of its kind has, in the unit shown: what its settings
    // show as changed from, and go back to. Its presets are its own.
    let mut new = ToolSpec {
        kind: tool.kind,
        number: tool.number,
        presets: tool.presets.clone(),
        ..new_tool(m)
    };
    fit_kind(&mut new, m);
    let mut d = Form::of(&*tool, &new).keeps_none(IN_THE_LIBRARY);
    // A tab named by a term says first what that is.
    if let Some(what) = page.what() {
        widgets::hint(ui, what);
        ui.add_space(theme::SPACE_4);
    }
    if page == Page::Presets {
        // Its list of presets is picked from even when nothing can be changed.
        speeds(
            ui,
            &mut d,
            tool,
            m,
            (&errors, &preset_errors),
            (editable, work_for),
        );
        d.apply(tool);
        return;
    }
    ui.add_enabled_ui(editable, |ui| match page {
        Page::General => form(ui, "general", |ui| general(ui, &mut d, tool)),
        Page::Cutter => form(ui, "cutter", |ui| cutter(ui, &mut d, tool, m, &errors)),
        Page::Holder => holder(ui, &mut d, tool, m, &errors),
        Page::Presets => {}
        Page::Post => form(ui, "post", |ui| post(ui, &mut d, tool)),
    });
    d.apply(tool);
}

/// A new tool as the library makes one while lengths are shown in `m`: its
/// diameter 6 mm, or a quarter of an inch in inches
/// ([`starting::TOOL_DIAMETER`]).
pub fn new_tool(m: Measure) -> ToolSpec {
    ToolSpec {
        diameter: starting::TOOL_DIAMETER.of(m.length_unit()),
        ..ToolSpec::default()
    }
}

/// What a tool of its kind must have that a tool may be without, as choosing
/// the kind gives it: a cone's angle, 90° until set; a thread mill's pitch, a
/// millimetre until set, or 20 threads an inch while lengths are shown in
/// inches ([`starting::THREAD_PITCH`]).
fn fit_kind(tool: &mut ToolSpec, m: Measure) {
    if tool.kind == ToolKind::Cone && tool.angle.is_none() {
        tool.angle = Some(90.0);
    }
    if tool.kind == ToolKind::ThreadMill && tool.pitch.is_none() {
        tool.pitch = Some(starting::THREAD_PITCH.of(m.length_unit()));
    }
}

/// A tool whose kind has just been changed: its angle, a cone's included
/// angle, a drill's point or a thread mill's profile, means something else
/// in each, so it goes to the new kind's own ([`fit_kind`]).
fn kind_changed(tool: &mut ToolSpec, m: Measure) {
    tool.angle = None;
    fit_kind(tool, m);
}

fn general(ui: &mut egui::Ui, d: &mut Form<ToolSpec>, tool: &mut ToolSpec) {
    d.row(ui, &lib::DESCRIPTION, "comment", |ui| {
        ui.add(field::text(&mut tool.comment).width(220.0));
    });
    opt_text(
        ui,
        d,
        (&lib::VENDOR, "vendor"),
        &mut tool.vendor,
        "e.g. Amana",
    );
    opt_text(
        ui,
        d,
        (&lib::PRODUCT, "product"),
        &mut tool.product,
        "the maker's part number",
    );
    d.row(ui, &lib::MATERIAL, "material", |ui| {
        choice::select(
            ui,
            "material",
            &mut tool.material,
            &[None, Some(ToolMaterial::Carbide), Some(ToolMaterial::Hss)],
            |m| match m {
                None => NOT_SET,
                Some(ToolMaterial::Carbide) => "carbide",
                Some(ToolMaterial::Hss) => "HSS",
            },
        );
    });
    d.row(ui, &lib::COATING, "coating", |ui| {
        let choices: Vec<Option<Coating>> = std::iter::once(None)
            .chain(Coating::ALL.map(Some))
            .collect();
        choice::select(ui, "coating", &mut tool.coating, &choices, |c| {
            c.map_or(NOT_SET, Coating::name)
        });
    });
    d.row(ui, &lib::CENTRE_CUTTING, "centre_cutting", |ui| {
        choice::segmented(ui, &mut tool.centre_cutting, &choice::NOT_SURE_YES_NO);
    });
}

fn cutter(
    ui: &mut egui::Ui,
    d: &mut Form<ToolSpec>,
    tool: &mut ToolSpec,
    m: Measure,
    errors: &[ToolFieldError],
) {
    let was = tool.kind;
    d.row(ui, &lib::KIND, "kind", |ui| {
        choice::select(
            ui,
            "kind",
            &mut tool.kind,
            &[
                ToolKind::Flat,
                ToolKind::Ball,
                ToolKind::Bullnose,
                ToolKind::Cone,
                ToolKind::Drill,
                ToolKind::ThreadMill,
            ],
            |k| kind_name(*k),
        );
    });
    if tool.kind != was {
        kind_changed(tool, m);
    }
    fit_kind(tool, m);
    // Twice a bull nose's corner at least, and wider than a cone's tip.
    let narrowest = match tool.kind {
        ToolKind::Bullnose => Some((2.0 * tool.corner, false)),
        ToolKind::Cone => Some((tool.tip_diameter, true)),
        _ => None,
    };
    row(ui, d, &lib::DIAMETER, errors, "diameter", |ui| {
        let f = m
            .field(&mut tool.diameter, Quantity::Length)
            .within(limits::DIAMETER);
        ui.add(match narrowest {
            Some((least, true)) => f.more_than(least),
            Some((least, false)) => f.at_least(least),
            None => f,
        });
    });
    if tool.kind == ToolKind::Bullnose {
        // No more than the tool's radius, which makes it a ball.
        let radius = tool.diameter / 2.0;
        row(ui, d, &lib::CORNER, errors, "corner", |ui| {
            ui.add(
                m.field(&mut tool.corner, Quantity::Length)
                    .within(limits::CORNER)
                    .at_most(radius),
            );
        });
    }
    if tool.kind == ToolKind::Drill {
        row(ui, d, &lib::POINT_ANGLE, errors, "angle", |ui| {
            let mut a = tool.angle.unwrap_or(DRILL_POINT);
            if ui
                .add(m.field(&mut a, Quantity::Angle).within(limits::ANGLE))
                .changed()
            {
                tool.angle = ((a - DRILL_POINT).abs() > 1e-9).then_some(a);
            }
        });
    }
    if tool.kind == ToolKind::Cone {
        row(ui, d, &lib::ANGLE, errors, "angle", |ui| {
            if let Some(a) = tool.angle.as_mut() {
                ui.add(m.field(a, Quantity::Angle).within(limits::ANGLE));
                ui.label(widgets::hint_text("included"));
            }
        });
        // Less than the tool's diameter, or it is no cone.
        let most = tool.diameter;
        row(ui, d, &lib::TIP_DIAMETER, errors, "tip_diameter", |ui| {
            ui.add(
                m.field(&mut tool.tip_diameter, Quantity::Length)
                    .within(limits::TIP_DIAMETER)
                    .less_than(most),
            );
        });
    }
    if tool.kind == ToolKind::ThreadMill {
        row(ui, d, &lib::THREAD_PITCH, errors, "pitch", |ui| {
            if let Some(p) = tool.pitch.as_mut() {
                ui.add(m.field(p, Quantity::Length).within(limits::PITCH));
            }
        });
        row(ui, d, &lib::PROFILE_ANGLE, errors, "angle", |ui| {
            let mut a = tool.thread_profile();
            if ui
                .add(m.field(&mut a, Quantity::Angle).within(limits::ANGLE))
                .changed()
            {
                tool.angle = ((a - THREAD_PROFILE).abs() > 1e-9).then_some(a);
            }
            ui.label(widgets::hint_text("included"));
        });
    }
    row(ui, d, &lib::FLUTES, errors, "flutes", |ui| {
        choice::optional(ui, &mut tool.flutes, 2, NOT_SET, |ui, f| {
            ui.add(m.field(f, Quantity::Count).within(limits::FLUTES));
        });
    });
    let flutes = tool.assumed_flute_length();
    opt_length(
        ui,
        d,
        m,
        (&lib::FLUTE_LENGTH, limits::LENGTH, between(tool, 0)),
        (&mut tool.flute_length, flutes),
        errors,
        "flute_length",
    );
    opt_length(
        ui,
        d,
        m,
        (&lib::SHOULDER, limits::LENGTH, between(tool, 1)),
        (&mut tool.shoulder_length, 2.5 * tool.diameter),
        errors,
        "shoulder_length",
    );
}

fn holder(
    ui: &mut egui::Ui,
    d: &mut Form<ToolSpec>,
    tool: &mut ToolSpec,
    m: Measure,
    errors: &[ToolFieldError],
) {
    form(ui, "shank", |ui| {
        opt_length(
            ui,
            d,
            m,
            (&lib::SHANK, limits::LENGTH, NOT_HELD),
            (&mut tool.shank_diameter, tool.diameter),
            errors,
            "shank_diameter",
        );
        let assumed_stickout = tool.assumed_stickout();
        opt_length(
            ui,
            d,
            m,
            (&lib::STICKOUT, limits::LENGTH, between(tool, 2)),
            (&mut tool.stickout, assumed_stickout),
            errors,
            "stickout",
        );
        opt_length(
            ui,
            d,
            m,
            (&lib::OVERALL, limits::LENGTH, between(tool, 3)),
            (&mut tool.overall_length, 8.0 * tool.diameter),
            errors,
            "overall_length",
        );
        row(ui, d, &lib::HOLDER, errors, "holder", |ui| {
            let default = Holder {
                name: String::new(),
                segments: vec![HolderSegment::cylinder(32.0, 20.0)],
            };
            choice::optional(ui, &mut tool.holder, default, NOT_SET, |ui, h| {
                ui.add(
                    field::text(&mut h.name)
                        .hint("name, e.g. ER20")
                        .width(160.0),
                );
            });
            // A standard one, copied onto the tool to be changed there.
            ui.menu_button("Standard…", |ui| {
                for h in camcraft_session::builtin_holders() {
                    if ui.button(&h.name).clicked() {
                        tool.holder = Some(h);
                        ui.close();
                    }
                }
            });
        });
    });
    let Some(h) = tool.holder.as_mut() else {
        return;
    };
    ui.add_space(theme::SPACE_5);
    segments(
        ui,
        ("holder-segments", "Holder sections", &lib::HOLDER_SECTION),
        ("holder.segments", limits::HOLDER),
        &mut h.segments,
        m,
        |_, _| {},
    );
}

/// Segments from a face up, each a cylinder or a taper, in a small table of
/// their own under a title: a holder's from its collet up, as a tool's Holder
/// tab has them, or a spindle's nose from its nut up, as a machine's has. A
/// button adds one on top, as wide as the one below it, and each row has one
/// to take it out; `more` puts other ways to fill them beside the button.
/// `(id, title, topic)` name the table, head it and say what a segment is;
/// `(at, range)` are where the segments are in what they are of, and what
/// its check holds each of a segment's sizes to.
pub fn segments(
    ui: &mut egui::Ui,
    (id, title, topic): (&str, &str, &Topic),
    (at, range): (&str, Range),
    segments: &mut Vec<HolderSegment>,
    m: Measure,
    more: impl FnOnce(&mut egui::Ui, &mut Vec<HolderSegment>),
) {
    ui.horizontal(|ui| {
        ui.label(widgets::section_label(title)).help(topic);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::button(
                ui,
                Variant::Ghost,
                Size::Sm,
                Some(Icon::Plus),
                "Add section",
            )
            .clicked()
            {
                let below = segments.last().map_or(32.0, |s| s.upper_diameter);
                segments.push(HolderSegment::cylinder(below, 10.0));
            }
            more(ui, segments);
        });
    });
    let mut remove = None;
    egui::Grid::new(id)
        .num_columns(5)
        .spacing([theme::SPACE_3, theme::ROW_GAP])
        .show(ui, |ui| {
            for (i, seg) in segments.iter_mut().enumerate() {
                ui.label(
                    widgets::mono(format!("{}", i + 1), theme::TEXT_SM)
                        .color(theme::egui_color(theme::text_4())),
                );
                // A taper's two diameters; the same twice is a cylinder.
                for (v, prefix, setting) in [
                    (&mut seg.lower_diameter, "Ø", "lower_diameter"),
                    (&mut seg.upper_diameter, "to Ø", "upper_diameter"),
                    (&mut seg.length, "L", "length"),
                ] {
                    ui.add(
                        m.field(v, Quantity::Length)
                            .within(range)
                            .prefix(prefix)
                            .setting(format!("{at}.{i}.{setting}")),
                    )
                    .help(topic);
                }
                if widgets::icon_button(ui, Icon::X, "remove this section").clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
    if let Some(i) = remove {
        segments.remove(i);
    }
}

/// The spindle speed the tool cuts at, then its presets: a list to pick one
/// from, and the one picked below it.
fn speeds(
    ui: &mut egui::Ui,
    d: &mut Form<ToolSpec>,
    tool: &mut ToolSpec,
    m: Measure,
    (errors, preset_errors): (&[ToolFieldError], &[ToolFieldError]),
    (editable, work_for): (bool, &WorkFor),
) {
    ui.add_enabled_ui(editable, |ui| {
        form(ui, "spindle", |ui| {
            row(ui, d, &lib::TOOL_SPINDLE, errors, "rpm", |ui| {
                ui.add(m.field(&mut tool.rpm, Quantity::Speed).within(limits::RPM));
            });
            let mut rpm = Some(tool.rpm);
            surface_speed_row(ui, (d, "rpm"), &mut rpm, tool.diameter, m);
            if let Some(r) = rpm {
                tool.rpm = r;
            }
        })
    });
    ui.add_space(theme::SPACE_5);
    presets(ui, tool, m, preset_errors, (editable, work_for));
}

fn post(ui: &mut egui::Ui, d: &mut Form<ToolSpec>, tool: &mut ToolSpec) {
    widgets::row(ui, &lib::NUMBER, |ui| {
        ui.add(
            field::number(&mut tool.number)
                .of(Quantity::Count)
                .within(limits::NUMBER)
                .prefix("T")
                .setting("number"),
        );
    });
    // A left-hand cutter's counter-clockwise is in the row's help.
    d.row(ui, &lib::SPINDLE_TURNS, "spindle", |ui| {
        choice::select(
            ui,
            "spindle",
            &mut tool.spindle,
            &[
                SpindleDirection::Clockwise,
                SpindleDirection::CounterClockwise,
            ],
            |d| match d {
                SpindleDirection::Clockwise => "clockwise (M3)",
                SpindleDirection::CounterClockwise => "counter-clockwise (M4)",
            },
        );
    });
    d.row(ui, &lib::COOLANT, "coolant", |ui| {
        choice::select(
            ui,
            "coolant",
            &mut tool.coolant,
            &[Coolant::Off, Coolant::Flood, Coolant::Mist],
            |c| match c {
                Coolant::Off => "off",
                Coolant::Flood => "flood (M8)",
                Coolant::Mist => "mist (M7)",
            },
        );
    });
}

/// The tool's presets: a list with a way to add, copy, reorder and remove them,
/// and to work one out for the open job's metal, and the one picked shown in
/// full below. A new operation gets the one for its stock's material, and
/// where none is, the first.
fn presets(
    ui: &mut egui::Ui,
    tool: &mut ToolSpec,
    m: Measure,
    errors: &[ToolFieldError],
    (editable, work_for): (bool, &WorkFor),
) {
    let mut act = None;
    ui.horizontal(|ui| {
        ui.label(widgets::section_label("Presets"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if editable
                && widgets::button(ui, Variant::Ghost, Size::Sm, Some(Icon::Plus), "Add preset")
                    .clicked()
            {
                act = Some(PresetAction::Add);
            }
            if editable && let Some(material) = work_for.material.filter(|m| m.kind.is_metal()) {
                // Worked out once a frame: the button, or why it cannot be.
                let worked = presets::work_out(tool, material, work_for.machine());
                let label = format!("Work out for {}", material.name());
                let r = ui
                    .add_enabled_ui(worked.is_ok(), |ui| {
                        widgets::button(ui, Variant::Ghost, Size::Sm, None, &label)
                    })
                    .inner
                    .help(&lib::WORK_OUT)
                    .on_disabled_hover_text(
                        worked
                            .as_ref()
                            .err()
                            .map_or_else(String::new, ToString::to_string),
                    );
                if r.clicked()
                    && let Ok(w) = worked
                {
                    act = Some(PresetAction::WorkedOut(Box::new(w.preset)));
                }
            }
        });
    });
    if tool.presets.is_empty() {
        ui.label(widgets::hint_text(
            "No presets yet. Add one for each way you use this tool, for example \
             Roughing and Finishing.",
        ));
    }

    let picked_id = ui.id().with("preset-picked");
    let count = tool.presets.len();
    let mut picked = ui
        .data(|d| d.get_temp::<usize>(picked_id))
        .unwrap_or(0)
        .min(count.saturating_sub(1));
    for (i, p) in tool.presets.iter().enumerate() {
        let bad = errors.iter().any(|e| e.preset == Some(i));
        let on = i == picked;
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::CONTROL_MD),
            egui::Sense::click(),
        );
        if response.clicked() {
            picked = i;
        }
        widgets::list_row_background(ui, rect, on, response.hovered());
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(egui::vec2(theme::SPACE_3, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let name = if p.name.trim().is_empty() {
            "(unnamed)"
        } else {
            p.name.as_str()
        };
        let color = if bad {
            widgets::Level::Err.color()
        } else if on {
            theme::egui_color(theme::text_1())
        } else {
            theme::egui_color(theme::text_2())
        };
        row.label(egui::RichText::new(name).color(color));
        if i == 0 {
            widgets::tag(&mut row, "default").on_hover_text(
                "A new operation with this tool uses this preset when no other preset is for \
                 its stock's material.",
            );
        }
        // Picked, its row has its buttons, and its card says it was worked out.
        if p.worked_out && !(on && editable) {
            widgets::tag(&mut row, "worked out").on_hover_text(
                "camcraft worked out this preset, and it has not been changed since.",
            );
        }
        row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if on && editable {
                if widgets::icon_button(ui, Icon::Trash, "remove this preset").clicked() {
                    act = Some(PresetAction::Remove(i));
                }
                if widgets::icon_button(ui, Icon::Copy, "duplicate this preset").clicked() {
                    act = Some(PresetAction::Copy(i));
                }
                ui.add_enabled_ui(i + 1 < count, |ui| {
                    if widgets::icon_button(ui, Icon::ChevronDown, "move down").clicked() {
                        act = Some(PresetAction::Down(i));
                    }
                });
                ui.add_enabled_ui(i > 0, |ui| {
                    if widgets::icon_button(ui, Icon::ChevronUp, "move up").clicked() {
                        act = Some(PresetAction::Up(i));
                    }
                });
            } else {
                ui.label(
                    widgets::mono(preset_summary(p, m), theme::TEXT_SM)
                        .color(theme::egui_color(theme::text_3())),
                );
            }
        });
    }

    ui.add_enabled_ui(editable, |ui| preset_card(ui, tool, picked, m, errors));

    if let Some(act) = act {
        apply_preset_action(tool, act, &mut picked);
    }
    ui.data_mut(|d| d.insert_temp(picked_id, picked));
}

/// Something done to the list of presets, applied once it is drawn.
enum PresetAction {
    Add,
    /// A preset worked out for the open job's metal: it takes the place of
    /// one worked out before for that metal and not changed since, or is
    /// added.
    WorkedOut(Box<Preset>),
    Up(usize),
    Down(usize),
    Copy(usize),
    Remove(usize),
}

/// The preset picked, `picked`, in full, in a card below the list.
fn preset_card(
    ui: &mut egui::Ui,
    tool: &mut ToolSpec,
    picked: usize,
    m: Measure,
    errors: &[ToolFieldError],
) {
    let (diameter, flutes, rpm) = (tool.diameter, tool.flutes, tool.rpm);
    let drill = tool.kind == ToolKind::Drill;
    if let Some(p) = tool.presets.get_mut(picked) {
        ui.add_space(theme::SPACE_3);
        let mine: Vec<ToolFieldError> = errors
            .iter()
            .filter(|e| e.preset == Some(picked))
            .cloned()
            .collect();
        ui.push_id(("preset", picked), |ui| {
            widgets::card(
                ui,
                None,
                |_| {},
                |ui| {
                    let new = Preset {
                        name: p.name.clone(),
                        ..Preset::default()
                    };
                    let before = p.clone();
                    let mut d = Form::of(&*p, &new).keeps_none(IN_THE_LIBRARY);
                    form(ui, "preset-fields", |ui| {
                        preset_fields(ui, &mut d, p, (diameter, flutes, rpm, drill), m, &mine);
                    });
                    d.apply(p);
                    no_grade_unless_steel(p, before.material);
                    // Changed, it is no longer what camcraft worked out.
                    if p.worked_out && !p.same_values(&before) {
                        p.worked_out = false;
                    }
                    if p.worked_out && !p.comment.is_empty() {
                        ui.add_space(theme::SPACE_2);
                        widgets::hint(ui, &p.comment);
                    }
                },
            );
        });
    }
}

/// A preset whose material was `was` and is now no steel, chosen or reset,
/// lets go of the grade it had: a grade is a steel's. Left alone otherwise,
/// so drawing a preset never changes it.
fn no_grade_unless_steel(p: &mut Preset, was: Option<MaterialKind>) {
    if p.material != was && p.material != Some(MaterialKind::Steel) {
        p.grade = None;
    }
}

/// Do `action` to `tool`'s presets, and pick the one it leaves in hand.
fn apply_preset_action(tool: &mut ToolSpec, action: PresetAction, picked: &mut usize) {
    match action {
        PresetAction::Add => {
            let name = free_preset_name(&tool.presets, "Preset");
            tool.presets.push(Preset {
                name,
                rpm: Some(tool.rpm),
                ..Preset::default()
            });
            *picked = tool.presets.len() - 1;
        }
        PresetAction::WorkedOut(p) => {
            let mut p = *p;
            let before = tool
                .presets
                .iter_mut()
                .enumerate()
                .find(|(_, q)| q.worked_out && q.material == p.material && q.grade == p.grade);
            match before {
                Some((i, q)) => {
                    p.name = std::mem::take(&mut q.name);
                    *q = p;
                    *picked = i;
                }
                None => {
                    p.name = free_preset_name(&tool.presets, &p.name);
                    tool.presets.push(p);
                    *picked = tool.presets.len() - 1;
                }
            }
        }
        PresetAction::Up(i) => {
            tool.presets.swap(i - 1, i);
            *picked = i - 1;
        }
        PresetAction::Down(i) => {
            tool.presets.swap(i, i + 1);
            *picked = i + 1;
        }
        PresetAction::Copy(i) => {
            if let Some(p) = tool.presets.get(i).cloned() {
                let name = free_preset_name(&tool.presets, &p.name);
                tool.presets.insert(i + 1, Preset { name, ..p });
                *picked = i + 1;
            }
        }
        PresetAction::Remove(i) => {
            tool.presets.remove(i);
            *picked = i.saturating_sub(1);
        }
    }
}

/// A preset in a line: its speed and feed, the two a person compares.
fn preset_summary(p: &Preset, m: Measure) -> String {
    let rpm = p.rpm.map(|r| format!("{r} rev/min"));
    let feed = p
        .feed
        .map(|f| format!("{} {}", m.feed_number(f), m.feed_unit()));
    let parts: Vec<String> = [rpm, feed].into_iter().flatten().collect();
    if parts.is_empty() {
        "no speeds".into()
    } else {
        parts.join(" · ")
    }
}

fn preset_fields(
    ui: &mut egui::Ui,
    d: &mut Form<Preset>,
    p: &mut Preset,
    (diameter, flutes, tool_rpm, drill): (f64, Option<u32>, u32, bool),
    m: Measure,
    errors: &[ToolFieldError],
) {
    row(ui, d, &lib::PRESET_NAME, errors, "presets.name", |ui| {
        ui.add(field::text(&mut p.name).width(180.0));
    });
    d.row(ui, &lib::NOTE, "comment", |ui| {
        ui.add(
            field::text(&mut p.comment)
                .hint("e.g. from the maker's chart")
                .width(180.0),
        );
    });
    d.row(ui, &lib::PRESET_FOR, "material", |ui| {
        let choices: Vec<Option<MaterialKind>> = std::iter::once(None)
            .chain(MaterialKind::ALL.map(Some))
            .collect();
        choice::select(ui, "preset-for", &mut p.material, &choices, |k| {
            k.map_or("any material", MaterialKind::name)
        });
    });
    // A grade is a steel's: asked only of one for a steel, and let go where
    // the material is no longer one ([`preset_card`]).
    if p.material == Some(MaterialKind::Steel) {
        row(ui, d, &lib::PRESET_GRADE, errors, "presets.grade", |ui| {
            let choices: Vec<Option<Grade>> =
                std::iter::once(None).chain(Grade::ALL.map(Some)).collect();
            choice::select(ui, "preset-grade", &mut p.grade, &choices, |g| {
                g.map_or("not set, using mild", Grade::name)
            });
        });
    }
    row(ui, d, &lib::PRESET_SPINDLE, errors, "presets.rpm", |ui| {
        choice::optional(ui, &mut p.rpm, tool_rpm, NOT_SET, |ui, rpm| {
            ui.add(m.field(rpm, Quantity::Speed).within(limits::RPM));
        });
    });
    // What the spindle turns at with it: its own speed, or the tool's where it
    // gives none.
    let turning = p.rpm.or(Some(tool_rpm));
    let mut rpm = turning;
    surface_speed_row(ui, (d, "rpm"), &mut rpm, diameter, m);
    if rpm != turning {
        p.rpm = rpm;
    }
    let plunge_feed = |ui: &mut egui::Ui, d: &mut Form<Preset>, p: &mut Preset| {
        opt_feed(
            ui,
            d,
            m,
            &feeds::PLUNGE_FEED,
            &mut p.plunge_feed,
            errors,
            "presets.plunge_feed",
        );
    };
    // A drill only drills, and a drilling takes the speed and the feed down
    // from a preset and nothing else: its feed down charted by the
    // revolution.
    if drill {
        plunge_feed(ui, d, p);
        let rpm = p.rpm.or(Some(tool_rpm));
        feed_per_rev_row(ui, (d, "plunge_feed"), &mut p.plunge_feed, rpm, m);
        return;
    }
    opt_feed(
        ui,
        d,
        m,
        &feeds::CUTTING_FEED,
        &mut p.feed,
        errors,
        "presets.feed",
    );
    chip_load_row(
        ui,
        (d, "feed"),
        &mut p.feed,
        p.rpm.or(Some(tool_rpm)),
        flutes,
        m,
    );
    plunge_feed(ui, d, p);
    opt_feed(
        ui,
        d,
        m,
        &lib::PRESET_RAMP_FEED,
        &mut p.ramp_feed,
        errors,
        "presets.ramp_feed",
    );
    row(
        ui,
        d,
        &lib::PRESET_RAMP_ANGLE,
        errors,
        "presets.ramp_angle",
        |ui| {
            choice::optional(ui, &mut p.ramp_angle, 3.0, NOT_SET, |ui, a| {
                ui.add(m.field(a, Quantity::Angle).within(job_limits::RAMP_ANGLE));
            });
        },
    );
    opt_length(
        ui,
        d,
        m,
        (&pass::STEPDOWN, limits::PRESET, NOT_HELD),
        (&mut p.stepdown, 0.5 * diameter),
        errors,
        "presets.stepdown",
    );
    opt_length(
        ui,
        d,
        m,
        (&pass::STEPOVER, limits::PRESET, NOT_HELD),
        (&mut p.stepover, 0.4 * diameter),
        errors,
        "presets.stepover",
    );
    row(
        ui,
        d,
        &lib::PRESET_STOCK_TO_LEAVE,
        errors,
        "presets.stock_to_leave",
        |ui| {
            choice::optional(
                ui,
                &mut p.stock_to_leave,
                StockToLeave::default(),
                NOT_SET,
                |ui, s| {
                    // Whichever operation it is applied to checks it with its tool.
                    let least = StockToLeave {
                        radial: -diameter / 2.0,
                        axial: f64::NEG_INFINITY,
                    };
                    let leave = (Leave::Both, limits::STOCK_TO_LEAVE);
                    m.stock_to_leave_fields(ui, ("stock_to_leave", s), leave, least);
                },
            );
        },
    );
}

/// The surface speed at `rpm`, which sets `rpm` when edited. Makers chart
/// cutters in this, and it holds across diameters.
pub fn surface_speed_row<T: Serialize + DeserializeOwned>(
    ui: &mut egui::Ui,
    (d, path): (&mut Form<T>, &str),
    rpm: &mut Option<u32>,
    diameter: f64,
    m: Measure,
) {
    d.row(ui, &feeds::SURFACE_SPEED, path, |ui| match *rpm {
        Some(r) if diameter > 0.0 => {
            let mut vc = cutting::surface_speed(diameter, f64::from(r));
            // Above nought, as the speed it sets.
            let response = ui.add(
                m.field(&mut vc, Quantity::SurfaceSpeed)
                    .worked_out()
                    .more_than(0.0),
            );
            if response.changed() {
                *rpm = Some(whole_rpm(cutting::rpm_for(diameter, vc)));
            }
        }
        _ => {
            widgets::hint(ui, "needs a spindle speed");
        }
    });
}

/// The chip load at `feed` and `rpm`, which sets the feed when edited.
pub fn chip_load_row<T: Serialize + DeserializeOwned>(
    ui: &mut egui::Ui,
    (d, path): (&mut Form<T>, &str),
    feed: &mut Option<f64>,
    rpm: Option<u32>,
    flutes: Option<u32>,
    m: Measure,
) {
    d.row(ui, &feeds::CHIP_LOAD, path, |ui| {
        match (*feed, rpm, flutes) {
            (Some(now), Some(rpm), Some(z)) if rpm > 0 && z > 0 => {
                let mut fz = cutting::chip_load(now, f64::from(rpm), z);
                // Above nought, as the feed it sets; a load says it is a
                // tooth's.
                let response = ui.add(
                    m.field(&mut fz, Quantity::ChipLoad)
                        .worked_out()
                        .more_than(0.0)
                        .unit(format!("{}/tooth", m.unit())),
                );
                if response.changed() {
                    *feed = Some(cutting::feed_for(fz, f64::from(rpm), z));
                }
            }
            (_, _, None) | (_, _, Some(0)) => {
                widgets::hint(ui, "needs the tool's flutes");
            }
            _ => {
                widgets::hint(ui, "needs a spindle speed and a cutting feed");
            }
        }
    });
}

/// How far a drill goes down a revolution at `feed` and `rpm`, which sets the
/// feed when edited: the figure drill makers chart.
pub fn feed_per_rev_row<T: Serialize + DeserializeOwned>(
    ui: &mut egui::Ui,
    (d, path): (&mut Form<T>, &str),
    feed: &mut Option<f64>,
    rpm: Option<u32>,
    m: Measure,
) {
    d.row(ui, &feeds::FEED_PER_REV, path, |ui| match (*feed, rpm) {
        (Some(now), Some(rpm)) if rpm > 0 => {
            let n = f64::from(rpm);
            let mut per_rev = now / n;
            // Above nought, as the feed it sets; a revolution's.
            let response = ui.add(
                m.field(&mut per_rev, Quantity::ChipLoad)
                    .worked_out()
                    .more_than(0.0)
                    .unit(format!("{}/rev", m.unit())),
            );
            if response.changed() {
                *feed = Some(per_rev * n);
            }
        }
        _ => {
            widgets::hint(ui, "needs a spindle speed and a plunge feed");
        }
    });
}

/// A spindle speed worked out from a surface speed, to the nearest rev/min:
/// at least one, as a speed must be, and no more than a count holds.
fn whole_rpm(rpm: f64) -> u32 {
    // Rounded and clamped first, so it fits.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = rpm.round().clamp(1.0, f64::from(u32::MAX)) as u32;
    whole
}

/// One row of a form, [`widgets::row`]: the label, then what `add` puts in,
/// bordered in red when the checks find `field` wrong, with why on the line
/// under it.
fn row<T: Serialize + DeserializeOwned>(
    ui: &mut egui::Ui,
    d: &mut Form<T>,
    topic: &Topic,
    errors: &[ToolFieldError],
    field: &str,
    add: impl FnOnce(&mut egui::Ui),
) {
    let why: Vec<&str> = errors
        .iter()
        .filter(|e| e.field == field)
        .map(|e| e.why.as_str())
        .collect();
    // A preset's fields are named from the tool, as its checks name them; its
    // own form has them from the preset.
    let path = field.strip_prefix("presets.").unwrap_or(field);
    d.row(ui, topic, path, |ui| {
        if !why.is_empty() {
            // The system's `invalid` field: an `--err` border, nothing louder.
            let err = egui::Stroke::new(1.0, widgets::Level::Err.color());
            let w = &mut ui.visuals_mut().widgets;
            w.inactive.bg_stroke = err;
            w.hovered.bg_stroke = err;
            w.active.bg_stroke = err;
        }
        field::marked(ui, !why.is_empty(), add);
    });
    for why in why {
        ui.label("");
        ui.add(egui::Label::new(widgets::error_text(why).size(theme::TEXT_SM)).wrap());
        ui.end_row();
    }
}

/// A length that need not be given: `value`, starting from `start` when it
/// is, held to `range`, its check's, and `held` between two others where
/// its check holds it so.
fn opt_length<T: Serialize + DeserializeOwned>(
    ui: &mut egui::Ui,
    d: &mut Form<T>,
    m: Measure,
    (topic, range, held): (&Topic, Range, Held),
    (value, start): (&mut Option<f64>, f64),
    errors: &[ToolFieldError],
    field: &str,
) {
    row(ui, d, topic, errors, field, |ui| {
        choice::optional(ui, value, start, NOT_SET, |ui, v| {
            let f = m.field(v, Quantity::Length).within(range);
            let f = match held.0 {
                Some(least) => f.at_least(least),
                None => f,
            };
            ui.add(match held.1 {
                Some(most) => f.at_most(most),
                None => f,
            });
        });
    });
}

/// The least and the most a length is held between, where it is.
type Held = (Option<f64>, Option<f64>);

/// A length held between no others.
const NOT_HELD: Held = (None, None);

/// What a tool's check holds its length `k` to, of its flute length,
/// shoulder length, stickout and overall length, tip upward: no shorter than
/// the last before it given, nor longer than the first after it.
fn between(tool: &ToolSpec, k: usize) -> Held {
    let order = [
        tool.flute_length,
        tool.shoulder_length,
        tool.stickout,
        tool.overall_length,
    ];
    let (before, after) = order.split_at(k);
    (
        before.iter().rev().find_map(|v| *v),
        after.iter().skip(1).find_map(|v| *v),
    )
}

fn opt_feed<T: Serialize + DeserializeOwned>(
    ui: &mut egui::Ui,
    d: &mut Form<T>,
    m: Measure,
    topic: &Topic,
    value: &mut Option<f64>,
    errors: &[ToolFieldError],
    field: &str,
) {
    row(ui, d, topic, errors, field, |ui| {
        choice::optional(ui, value, 1000.0, NOT_SET, |ui, v| {
            ui.add(m.field(v, Quantity::Feed).within(limits::PRESET));
        });
    });
}

fn opt_text(
    ui: &mut egui::Ui,
    d: &mut Form<ToolSpec>,
    (topic, path): (&Topic, &str),
    value: &mut Option<String>,
    hint: &str,
) {
    d.row(ui, topic, path, |ui| {
        // Nothing typed is none given.
        let now = value.clone().unwrap_or_default();
        ui.add(
            field::checked(now, |text| {
                *value = (!text.is_empty()).then(|| text.to_string());
                Ok(())
            })
            .hint(hint)
            .width(220.0),
        );
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]
mod tests;
