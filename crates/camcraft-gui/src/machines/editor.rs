//! The fields of one machine, drawn and edited, as the machine library edits
//! its machines: the only place a machine is edited, which every job that
//! has it follows.
//!
//! The fields are on tabs, as a tool's are: what it is, the tools loaded in it
//! ([`super::tool_table`]), its nose with a drawing of it holding a bit, what
//! its spindle does, and how it moves. A tab with something wrong on it
//! carries a red dot.

use camcraft_core::job::entries::Range;
use camcraft_core::job::limits::machine as limits;
use camcraft_core::job::quantity::Quantity;
use camcraft_core::job::{Coolant, Machine, MachineFault, ToolKind, ToolSpec};
use camcraft_session::library::Folder;
use eframe::egui;

use crate::help::Help;
use crate::help::topics::machine as topics;
use crate::machines::tool_table;
use crate::tools::drawing::paint_tool;
use crate::tools::editor::segments;
use crate::ui::field;
use crate::ui::field::choice;
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::widgets::{self, Icon, Size, Tab, Variant, form, hint};

/// The tabs, in order.
const GENERAL: usize = 0;
const TOOLS: usize = 1;
const NOSE: usize = 2;
const SPINDLE: usize = 3;
const MOTION: usize = 4;

/// What a machine's fields ask of the window that holds them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Asked {
    /// A machine profile file, for its post.
    pub profile: bool,
    /// What its Tools tab came to.
    pub tools: tool_table::Edited,
}

/// How wide the drawing of the nose is, beside its segments.
const PICTURE: f32 = 280.0;

/// Every field of `machine`, on tabs, edited in place, lengths shown in `m`
/// and kept in millimetres. `system` are the machines whose noses a nose can
/// start from, and `tools` the tool library its tool table is filled from,
/// none where that could not be read. A machine that is not `editable` shows
/// its fields greyed, its tabs still to look through.
pub fn machine_fields(
    ui: &mut egui::Ui,
    machine: &mut Machine,
    (system, tools): (&[(&str, Machine)], Option<&Folder>),
    m: Measure,
    editable: bool,
) -> Asked {
    let mut asked = Asked::default();
    let fault = machine.fault();
    let tabs = [
        Tab::new("General"),
        Tab::new("Tools")
            .count(machine.tool_table.len())
            .flagged(matches!(fault, Some(MachineFault::ToolZero))),
        Tab::new("Nose")
            .count(machine.nose.len())
            .flagged(matches!(fault, Some(MachineFault::Nose(_)))),
        Tab::new("Spindle").flagged(matches!(fault, Some(MachineFault::Spindle(_)))),
        Tab::new("Motion").flagged(matches!(
            fault,
            Some(MachineFault::Motion(_) | MachineFault::FastestFeed)
        )),
    ];
    let page = widgets::remembered_tabs(ui, ui.id().with("machine-page"), &tabs, GENERAL, None);
    if let Some(fault) = fault {
        widgets::error(ui, &format!("Not kept until fixed: {fault}."));
        ui.add_space(theme::SPACE_3);
    }
    if page == TOOLS {
        asked.tools = tool_table::show(ui, machine, tools, m, editable);
        return asked;
    }
    ui.add_enabled_ui(editable, |ui| match page {
        NOSE => nose(ui, machine, system, m),
        SPINDLE => spindle(ui, machine, system),
        MOTION => motion(ui, machine, m),
        _ => asked.profile = general(ui, machine),
    });
    asked
}

/// What the machine is, and its post. Whether a profile file was asked for.
fn general(ui: &mut egui::Ui, machine: &mut Machine) -> bool {
    let mut profile = false;
    form(ui, "machine-general", |ui| {
        widgets::row(ui, &topics::POST, |ui| {
            let builtin: Vec<String> = camcraft_session::builtin_posts()
                .map(str::to_string)
                .collect();
            let file = !camcraft_session::is_builtin_post(&machine.post);
            choice::select(ui, "post", &mut machine.post, &builtin, String::clone);
            if widgets::button(ui, Variant::Secondary, Size::Sm, None, "File…")
                .on_hover_text("load a machine profile from a file")
                .clicked()
            {
                profile = true;
            }
            if file {
                ui.label(widgets::mono(&machine.post, theme::TEXT_SM));
            }
        });
        widgets::row(ui, &topics::DESCRIPTION, |ui| {
            ui.add(
                field::text(&mut machine.description)
                    .hint("e.g. a 4 by 4 ft router, 80 mm spindle")
                    .width(360.0),
            );
        });
        widgets::row(ui, &topics::HOLDERS, |ui| {
            choice::toggle(
                ui,
                &mut machine.holders,
                "each tool sits in its own holder, as on a tool changer",
            );
        });
    });
    ui.add_space(theme::SPACE_5);
    hint(
        ui,
        "Changes here apply to every job that uses this machine. Jobs that are open \
         change at once, and other jobs change when you next open them. NC programs \
         already made for this machine need to be generated again.",
    );
    profile
}

/// What the spindle takes a tool in and what it does: the speeds it turns
/// at, its power and the speed it has all of it from, with the torque they
/// give, whether it reverses; and the machine's coolant, and whether it
/// roughs conventional. Each may be left out, and is then not checked. A
/// System mill's figures can be started from.
fn spindle(ui: &mut egui::Ui, machine: &mut Machine, system: &[(&str, Machine)]) {
    // Each speed held to its own rule, and the slowest and the speed it
    // has all its power from to no more than the fastest, as its check has
    // them.
    let (slowest, fastest) = (machine.min_rpm, machine.max_rpm);
    // The fastest no slower than either.
    let below_fastest = slowest.max(machine.rated_rpm);
    let rpm = |setting: &'static str, range: Range, (least, most): (Option<u32>, Option<u32>)| {
        move |ui: &mut egui::Ui, v: &mut u32| {
            let f = field::number(v)
                .of(Quantity::Speed)
                .within(range)
                .setting(setting);
            let f = match least {
                Some(least) => f.at_least(f64::from(least)),
                None => f,
            };
            ui.add(match most {
                Some(most) => f.at_most(f64::from(most)),
                None => f,
            });
        }
    };
    form(ui, "machine-spindle", |ui| {
        widgets::row(ui, &topics::SPINDLE, |ui| {
            ui.add(
                field::text(&mut machine.spindle)
                    .hint("e.g. ER20")
                    .width(160.0),
            );
        });
        widgets::row(ui, &topics::SLOWEST, |ui| {
            let field = rpm("min_rpm", limits::LEAST_RPM, (None, fastest));
            choice::optional(ui, &mut machine.min_rpm, 0, NOT_SET, field);
        });
        widgets::row(ui, &topics::FASTEST, |ui| {
            let field = rpm("max_rpm", limits::MOST_RPM, (below_fastest, None));
            choice::optional(ui, &mut machine.max_rpm, 24_000, NOT_SET, field);
        });
        widgets::row(ui, &topics::POWER, |ui| {
            choice::optional(ui, &mut machine.power, 2.2, NOT_SET, |ui, kw| {
                ui.add(
                    field::number(kw)
                        .of(Quantity::Power)
                        .within(limits::POWER)
                        .setting("power"),
                );
            });
        });
        let rated_absent = match machine.max_rpm {
            Some(most) => format!("its fastest speed, {most} rev/min"),
            None => NOT_SET.to_string(),
        };
        let rated_start = machine.max_rpm.unwrap_or(24_000);
        widgets::row(ui, &topics::RATED, |ui| {
            let field = rpm("rated_rpm", limits::RATED_RPM, (None, fastest));
            choice::optional(
                ui,
                &mut machine.rated_rpm,
                rated_start,
                &rated_absent,
                field,
            );
        });
        widgets::row(ui, &topics::REVERSES, |ui| {
            choice::segmented(ui, &mut machine.reverses, &choice::NOT_SURE_YES_NO);
        });
        widgets::row(ui, &topics::COOLANT, |ui| {
            choice::optional(ui, &mut machine.coolant, Vec::new(), NOT_SET, |ui, had| {
                for (kind, name) in [(Coolant::Flood, "Flood"), (Coolant::Mist, "Mist")] {
                    let mut has = had.contains(&kind);
                    if choice::toggle(ui, &mut has, name).changed() {
                        had.retain(|c| *c != kind);
                        if has {
                            had.push(kind);
                        }
                    }
                }
            });
        });
        widgets::row(ui, &topics::CONVENTIONAL, |ui| {
            choice::toggle(
                ui,
                &mut machine.rough_conventional,
                "its screws have play, so rough conventional",
            );
        });
    });
    ui.add_space(theme::SPACE_3);
    if let Some(torque) = torque_said(machine) {
        ui.label(
            egui::RichText::new(torque)
                .size(theme::TEXT_SM)
                .color(theme::egui_color(theme::text_2())),
        );
        ui.add_space(theme::SPACE_2);
    }
    start_spindle(ui, machine, system);
    ui.add_space(theme::SPACE_4);
    hint(
        ui,
        "These are your spindle's limits: its slowest and fastest speed, its power, and \
         whether it can run in reverse. They are on the label on the spindle or in its \
         manual. A job that asks for a speed outside these limits, or for reverse on a \
         spindle that cannot, fails its checks. A limit you leave empty is not checked.",
    );
}

/// What a spindle's torque is, as its figures give it, in a sentence: where
/// it says its power and a speed to rate it at.
pub(super) fn torque_said(machine: &Machine) -> Option<String> {
    let rated = machine.rated_rpm.or(machine.max_rpm)?;
    let low = machine.torque_at(0.0)?;
    let at = |rpm: u32| machine.torque_at(f64::from(rpm)).unwrap_or(low);
    Some(match machine.max_rpm.filter(|most| *most > rated) {
        Some(most) => format!(
            "Your spindle's torque is {low:.2} N·m up to {rated} rev/min. It falls to {:.2} \
             N·m at {most} rev/min.",
            at(most)
        ),
        None => {
            format!("Your spindle's torque is {low:.2} N·m at every speed up to {rated} rev/min.")
        }
    })
}

/// A menu of the System machines that say what their spindle does, one
/// chosen put in place of every figure on the tab but what the spindle takes
/// a tool in, each saying on hover what it is.
fn start_spindle(ui: &mut egui::Ui, machine: &mut Machine, system: &[(&str, Machine)]) {
    let says: Vec<&(&str, Machine)> = system
        .iter()
        .filter(|(_, m)| m.max_rpm.is_some() || m.power.is_some())
        .collect();
    if says.is_empty() {
        return;
    }
    ui.menu_button("Start from…", |ui| {
        ui.set_min_width(240.0);
        for (name, from) in says {
            if ui.button(*name).on_hover_text(&from.description).clicked() {
                *machine = Machine {
                    min_rpm: from.min_rpm,
                    max_rpm: from.max_rpm,
                    power: from.power,
                    rated_rpm: from.rated_rpm,
                    reverses: from.reverses,
                    coolant: from.coolant.clone(),
                    rough_conventional: from.rough_conventional,
                    ..machine.clone()
                };
                ui.close();
            }
        }
    })
    .response
    .on_hover_text("copy a System mill's spindle settings, then change what is different on yours");
}

/// The nose: a drawing of it holding a bit, beside its sections where the
/// window is wide enough for both, and above them where it is not, so the
/// sections' table and the words under it are never cut off.
fn nose(ui: &mut egui::Ui, machine: &mut Machine, system: &[(&str, Machine)], m: Measure) {
    // What the nose is, before anything about this one.
    hint(
        ui,
        "The nose is the end of the spindle around the tool. It is the collet nut, or \
         the place a tool's holder goes in, and the spindle's body above it. Enter its \
         shape, and camcraft checks that it never hits the stock or a fixture.",
    );
    ui.add_space(theme::SPACE_4);
    if ui.available_width() >= PICTURE + theme::SPACE_6 + SECTIONS {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| nose_picture(ui, machine, m));
            ui.add_space(theme::SPACE_6);
            ui.vertical(|ui| nose_sections(ui, machine, system, m));
        });
    } else {
        ui.vertical(|ui| nose_picture(ui, machine, m));
        ui.add_space(theme::SPACE_5);
        nose_sections(ui, machine, system, m);
    }
}

/// How wide the nose's table of sections is: a number, three sizes and the ×
/// that takes a section out.
const SECTIONS: f32 = 500.0;

/// The drawing of the nose holding a bit, with what it is drawn with under it.
fn nose_picture(ui: &mut egui::Ui, machine: &Machine, m: Measure) {
    ui.set_width(PICTURE);
    let (bit, said) = scale_bit(m, machine);
    paint_tool(ui, &bit, Some(machine), m);
    ui.add_space(theme::SPACE_2);
    ui.label(
        egui::RichText::new(said)
            .size(theme::TEXT_SM)
            .color(theme::egui_color(theme::text_4())),
    );
}

/// The nose's sections, and under them what to enter and where to measure
/// from.
fn nose_sections(ui: &mut egui::Ui, machine: &mut Machine, system: &[(&str, Machine)], m: Measure) {
    segments(
        ui,
        ("nose-segments", "Nose sections", &topics::NOSE_SECTION),
        ("nose", limits::NOSE),
        &mut machine.nose,
        m,
        |ui, nose| start_nose(ui, nose, system),
    );
    ui.add_space(theme::SPACE_4);
    hint(
        ui,
        match (machine.holders, machine.nose.is_empty()) {
            (true, true) => {
                "You have not entered a nose yet, so camcraft checks only each tool's \
                 holder. Choose Start from… to copy a common spindle's nose. Or add the \
                 sections yourself, measured upward from where the holder meets the spindle."
            }
            (true, false) => {
                "The sections run upward. The first starts where a tool's holder meets the \
                 spindle. Enter the end that takes the holder first, then the body."
            }
            (false, true) => {
                "You have not entered a nose yet, so camcraft checks only the bit, its shank \
                 and the tool's holder if it has one. Choose Start from… to copy a common \
                 spindle's nose. Or add the sections yourself, measured upward from the face \
                 of the collet nut."
            }
            (false, false) => {
                "The sections run upward. The first starts at the face of the collet nut, \
                 where the bit comes out. Enter the nut first, then the spindle's body."
            }
        },
    );
}

/// A menu of the System machines' noses, one chosen put in place of `nose`:
/// the spindles that hold the bit in their own collet, then the tool changers,
/// in the order the System machines are kept, by diameter and by taper, each
/// saying on hover what it is and where its figures are from.
fn start_nose(
    ui: &mut egui::Ui,
    nose: &mut Vec<camcraft_core::job::HolderSegment>,
    system: &[(&str, Machine)],
) {
    let with = |holders: bool| -> Vec<&(&str, Machine)> {
        system
            .iter()
            .filter(|(_, m)| !m.nose.is_empty() && m.holders == holders)
            .collect()
    };
    let groups = [
        ("Collet spindles", with(false)),
        ("Tool changers", with(true)),
    ];
    if groups.iter().all(|(_, g)| g.is_empty()) {
        return;
    }
    ui.menu_button("Start from…", |ui| {
        ui.set_min_width(240.0);
        for (heading, machines) in &groups {
            if machines.is_empty() {
                continue;
            }
            ui.label(widgets::section_label(heading));
            for (name, machine) in machines {
                if ui
                    .button(*name)
                    .on_hover_text(&machine.description)
                    .clicked()
                {
                    nose.clone_from(&machine.nose);
                    ui.close();
                }
            }
            ui.add_space(theme::SPACE_2);
        }
    })
    .response
    .on_hover_text("copy a common spindle's nose, then change what is different on yours");
}

/// The bit a nose is drawn holding, for scale, and what the drawing says of it:
/// a quarter-inch bit an inch out in inches, a 6 mm bit 25 mm out in
/// millimetres. On a tool changer it is in the first built-in holder for its
/// spindle's taper, where there is one.
fn scale_bit(m: Measure, machine: &Machine) -> (ToolSpec, String) {
    let (diameter, stickout, bit) = match m {
        Measure::Metric => (6.0, 25.0, "a 6 mm bit sticking out 25 mm"),
        Measure::Imperial => (6.35, 25.4, "a 1/4 in bit sticking out 1 in"),
    };
    let taper = format!("{} ", machine.spindle.trim());
    let holder = machine
        .holders
        .then(|| {
            camcraft_session::builtin_holders()
                .into_iter()
                .find(|h| h.name.starts_with(&taper))
        })
        .flatten();
    let said = match (&holder, machine.holders) {
        (Some(h), _) => format!("Shown with {bit} in holder {}, for scale.", h.name),
        (None, true) => {
            format!("Shown with {bit} and no holder, because no built-in holder fits this spindle.")
        }
        (None, false) => format!("Shown with {bit}, for scale."),
    };
    let tool = ToolSpec {
        kind: ToolKind::Flat,
        diameter,
        flute_length: Some(3.0 * diameter),
        shank_diameter: Some(diameter),
        stickout: Some(stickout),
        overall_length: Some(stickout + 25.0),
        holder,
        ..ToolSpec::default()
    };
    (tool, said)
}

/// The axes, in the order a machine's figures keep them.
const AXES: [&str; 3] = ["X", "Y", "Z"];

/// What a row shows while it is left empty, on the Spindle and Motion tabs.
const NOT_SET: &str = "not set";

/// What the × on the first row of the Motion tab says, and does.
const CLEAR_MOTION: &str = "clear all of these numbers";

/// How the machine moves and the fastest feed it is asked, in `m`'s units,
/// in rows laid out as the Spindle tab's ([decision 0053]): each axis's
/// *Top speed* and *Acceleration* and the *Junction deviation*, then the
/// *Fastest feed*. The seven figures of how it moves are all given or none:
/// while none is, each row says "not set" and is no field, since a figure
/// typed into one could not be kept without inventing the other six.
/// **Start from…** puts a kind of machine's figures in every row; the ×
/// ending the first row, or any of their fields' menus, takes them all out
/// again. A short hint ends it: where the figures come from, and whose they
/// still are when they are a kind's.
///
/// [decision 0053]: ../../../../docs/decisions/0053-how-a-machine-moves.md
fn motion(ui: &mut egui::Ui, machine: &mut Machine, m: Measure) {
    let kinds = camcraft_session::motion_kinds();
    // The kind the figures are still those of, if any.
    let started = machine
        .motion
        .and_then(|given| kinds.iter().find(|k| k.motion == given))
        .map(|k| k.name);
    let slower = machine
        .motion
        .map(|given| given.top_speed[0].min(given.top_speed[1]));
    // What motion is, before its figures.
    hint(
        ui,
        "These numbers tell camcraft how fast your machine really moves, so the run \
         times it shows are close to what you will see. Leave them empty and times are \
         worked out from the feed rates alone, which comes out too short.",
    );
    ui.add_space(theme::SPACE_4);
    let mut clear = false;
    form(ui, "machine-motion", |ui| {
        for (k, axis) in AXES.iter().enumerate() {
            let label = format!("{} {axis}", topics::TOP_SPEED.title);
            widgets::row_as(ui, &label, &topics::TOP_SPEED, |ui| {
                let figure = machine.motion.as_mut().and_then(|g| g.top_speed.get_mut(k));
                clear |= motion_figure(ui, figure, k == 0, |ui, v| {
                    ui.add(
                        m.field(v, Quantity::Feed)
                            .within(limits::TOP_SPEED)
                            .setting(format!("motion.top_speed.{k}")),
                    );
                });
            });
        }
        for (k, axis) in AXES.iter().enumerate() {
            let label = format!("{} {axis}", topics::ACCELERATION.title);
            widgets::row_as(ui, &label, &topics::ACCELERATION, |ui| {
                let figure = machine
                    .motion
                    .as_mut()
                    .and_then(|g| g.acceleration.get_mut(k));
                clear |= motion_figure(ui, figure, false, |ui, v| {
                    ui.add(
                        m.field(v, Quantity::Acceleration)
                            .within(limits::ACCELERATION)
                            .setting(format!("motion.acceleration.{k}")),
                    );
                });
            });
        }
        widgets::row(ui, &topics::JUNCTION, |ui| {
            let figure = machine.motion.as_mut().map(|g| &mut g.junction_deviation);
            clear |= motion_figure(ui, figure, false, |ui, v| {
                // A deviation is in thousandths: a length's step would be a
                // hundred of it.
                ui.add(
                    m.field(v, Quantity::Length)
                        .within(limits::JUNCTION_DEVIATION)
                        .step(0.001)
                        .setting("motion.junction_deviation"),
                );
            });
        });
        widgets::row(ui, &topics::FASTEST_FEED, |ui| {
            let absent = match slower {
                Some(v) => format!(
                    "the slower of its X and Y top speeds, {} {}",
                    m.speed_number(v),
                    m.feed_unit()
                ),
                None => NOT_SET.to_string(),
            };
            choice::optional(
                ui,
                &mut machine.fastest_feed,
                slower.unwrap_or_else(|| {
                    camcraft_core::job::starting::FASTEST_FEED.of(m.length_unit())
                }),
                &absent,
                |ui, v| {
                    ui.add(
                        m.field(v, Quantity::Feed)
                            .within(limits::FASTEST_FEED)
                            .setting("fastest_feed"),
                    );
                },
            );
        });
    });
    if clear {
        machine.motion = None;
    }
    ui.add_space(theme::SPACE_3);
    if let Some(kind) = start_motion(ui, m, &kinds) {
        machine.motion = Some(kind.motion);
    }
    ui.add_space(theme::SPACE_4);
    let said = match (machine.motion.is_some(), started) {
        (false, _) => "You have not entered these numbers yet. Choose Start from… and \
                       pick the kind of machine most like yours. Then change each number \
                       to your own, from your controller's axis settings."
            .to_string(),
        (true, Some(kind)) => format!(
            "These are the numbers of “{kind}”. They are a starting point, not your \
             machine's own. Change each one to yours, from your controller's axis settings."
        ),
        (true, None) => "These numbers come from your controller's axis settings. The run \
                         times camcraft shows use them."
            .to_string(),
    };
    hint(ui, &said).help(&topics::MOTION);
}

/// One figure of how the machine moves, in its row: where the machine says
/// how it moves, its field, `add`, which its menu offers to leave out, and
/// where `first` the × that takes every figure out; where it does not,
/// "not set", which is no field. Whether every figure was asked to be taken
/// out.
fn motion_figure(
    ui: &mut egui::Ui,
    figure: Option<&mut f64>,
    first: bool,
    add: impl FnOnce(&mut egui::Ui, &mut f64),
) -> bool {
    let Some(v) = figure else {
        // `--text-4`, the quietest, as the Spindle tab's rows not set.
        ui.label(egui::RichText::new(NOT_SET).color(theme::egui_color(theme::text_4())));
        return false;
    };
    let ((), asked) = field::may_leave_out(ui, |ui| add(ui, v));
    let cleared = first && {
        let r = widgets::aside_icon_button(ui, Icon::X, CLEAR_MOTION);
        crate::ui::typed::note_input(crate::ui::typed::Input::LeftOut, r.id);
        r.clicked()
    };
    asked || cleared
}

/// A menu of the kinds of machine to start how it moves from, lightest built
/// first, a line each: its name, and its top speed and acceleration across
/// and in Z in `m`'s units, in columns to compare at a glance, saying on
/// hover what machines are of the kind and where its figures come from. The
/// one chosen, if one was.
fn start_motion<'k>(
    ui: &mut egui::Ui,
    m: Measure,
    kinds: &'k [camcraft_session::MotionKind],
) -> Option<&'k camcraft_session::MotionKind> {
    let mut picked = None;
    ui.menu_button("Start from…", |ui| {
        let table = KindTable::new(ui, m, kinds);
        table.header(ui, m);
        for (kind, figures) in kinds.iter().zip(&table.figures) {
            if table.line(ui, kind, figures).clicked() {
                picked = Some(kind);
                ui.close();
            }
        }
    })
    .response
    .on_hover_text("copy the numbers of a machine like yours, then change what is different");
    picked
}

/// The menu of kinds laid out as a table: how wide its columns are, and each
/// kind's figures as they read in them.
struct KindTable {
    /// The width of the names, then of the top speeds, then of the
    /// accelerations.
    widths: [f32; 3],
    /// Each kind's top speed and acceleration, across then in Z.
    figures: Vec<[String; 2]>,
}

/// The gap between the table's columns.
const COLUMN_GAP: f32 = theme::SPACE_5;

/// A kind's top speed and its acceleration as its line in the menu reads
/// them, each across then in Z, in `m`'s units. Every kind is as quick in X
/// as in Y, so across is X. In millimetres each is whole; in inches a speed
/// is whole in/min and an acceleration to a tenth of an in/s², a light
/// router's Z being 2 in/s².
fn figures_of(m: Measure, kind: &camcraft_session::MotionKind) -> [String; 2] {
    let number = |v: f64, places: usize| match m {
        Measure::Metric => m.speed_number(v),
        Measure::Imperial => {
            let text = format!("{:.places$}", m.show(v));
            match text.strip_suffix(".0") {
                Some(whole) => whole.to_string(),
                None => text,
            }
        }
    };
    let pair = |a: f64, z: f64, places| format!("{} / {}", number(a, places), number(z, places));
    let t = &kind.motion;
    [
        pair(t.top_speed[0], t.top_speed[2], 0),
        pair(t.acceleration[0], t.acceleration[2], 1),
    ]
}

impl KindTable {
    fn new(ui: &egui::Ui, m: Measure, kinds: &[camcraft_session::MotionKind]) -> Self {
        let figures: Vec<[String; 2]> = kinds.iter().map(|k| figures_of(m, k)).collect();
        let name_font = egui::TextStyle::Button.resolve(ui.style());
        let mono = egui::FontId::monospace(theme::TEXT_SM);
        let small = egui::FontId::proportional(theme::TEXT_SM);
        let names = kinds
            .iter()
            .map(|k| widgets::text_width(ui, k.name, &name_font))
            .fold(0.0, f32::max);
        let column = |i: usize, heading: &str, under: &str| {
            figures
                .iter()
                .filter_map(|f| f.get(i))
                .map(|f| widgets::text_width(ui, f, &mono))
                .chain([
                    widgets::text_width(ui, heading, &small),
                    widgets::text_width(ui, under, &small),
                ])
                .fold(0.0, f32::max)
        };
        let headings = Self::headings(m);
        Self {
            widths: [
                names,
                column(0, headings[0].0, &headings[0].1),
                column(1, headings[1].0, &headings[1].1),
            ],
            figures,
        }
    }

    /// Each column of figures' heading, and the line under it saying what
    /// its two figures are and their unit.
    fn headings(m: Measure) -> [(&'static str, String); 2] {
        [
            (
                topics::TOP_SPEED.title,
                format!("across / Z, {}", m.feed_unit()),
            ),
            (
                topics::ACCELERATION.title,
                format!("across / Z, {}", m.acceleration_unit()),
            ),
        ]
    }

    /// The whole width of a line, its padding in.
    fn width(&self, ui: &egui::Ui) -> f32 {
        self.widths.iter().sum::<f32>() + 2.0 * COLUMN_GAP + 2.0 * ui.spacing().button_padding.x
    }

    /// Where the names start in a line starting at `left`, and where each
    /// column of figures ends, the figures being right-aligned.
    fn edges(&self, ui: &egui::Ui, left: f32) -> (f32, [f32; 2]) {
        let [names, speeds, accelerations] = self.widths;
        let start = left + ui.spacing().button_padding.x;
        let speeds_end = start + names + COLUMN_GAP + speeds;
        (start, [speeds_end, speeds_end + COLUMN_GAP + accelerations])
    }

    /// The headings over the figures, quiet, right-aligned over them.
    fn header(&self, ui: &mut egui::Ui, m: Measure) {
        let small = egui::FontId::proportional(theme::TEXT_SM);
        let line = ui.ctx().fonts_mut(|f| f.row_height(&small));
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(self.width(ui), 2.0 * line + theme::SPACE_1),
            egui::Sense::hover(),
        );
        let (_, rights) = self.edges(ui, rect.left());
        let painter = ui.painter();
        for ((heading, under), right) in Self::headings(m).iter().zip(rights) {
            painter.text(
                egui::pos2(right, rect.top()),
                egui::Align2::RIGHT_TOP,
                *heading,
                small.clone(),
                theme::egui_color(theme::text_3()),
            );
            painter.text(
                egui::pos2(right, rect.top() + line),
                egui::Align2::RIGHT_TOP,
                under,
                small.clone(),
                theme::egui_color(theme::text_4()),
            );
        }
        ui.add_space(theme::SPACE_1);
    }

    /// A kind's line, clicked or pressed as a menu's button is: its name,
    /// and its `figures` right-aligned in their columns; what it is on hover.
    fn line(
        &self,
        ui: &mut egui::Ui,
        kind: &camcraft_session::MotionKind,
        figures: &[String; 2],
    ) -> egui::Response {
        let size = egui::vec2(self.width(ui), ui.spacing().interact_size.y);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), kind.name)
        });
        if ui.is_rect_visible(rect) {
            let visuals = ui.style().interact(&response);
            let painter = ui.painter();
            painter.rect_filled(rect, visuals.corner_radius, visuals.weak_bg_fill);
            let (start, rights) = self.edges(ui, rect.left());
            let y = rect.center().y;
            painter.text(
                egui::pos2(start, y),
                egui::Align2::LEFT_CENTER,
                kind.name,
                egui::TextStyle::Button.resolve(ui.style()),
                visuals.text_color(),
            );
            for (text, right) in figures.iter().zip(rights) {
                painter.text(
                    egui::pos2(right, y),
                    egui::Align2::RIGHT_CENTER,
                    text,
                    egui::FontId::monospace(theme::TEXT_SM),
                    theme::egui_color(theme::text_2()),
                );
            }
        }
        response.on_hover_text(format!("{} {}", kind.examples, kind.source))
    }
}

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    /// The Motion tab of `machine`, as the machine library draws it, editable.
    fn motion_tab(machine: Machine) -> Harness<'static, Machine> {
        let mut fonts = false;
        let mut h = Harness::builder()
            .with_size(egui::vec2(900.0, 800.0))
            .build_ui_state(
                move |ui, machine: &mut Machine| {
                    if !fonts {
                        theme::apply(ui.ctx());
                        fonts = true;
                        return;
                    }
                    let id = ui.id().with("machine-page");
                    ui.data_mut(|d| d.insert_temp(id, MOTION));
                    machine_fields(ui, machine, (&[], None), Measure::Metric, true);
                },
                machine,
            );
        h.run();
        h.run();
        h
    }

    /// The labels of the rows of the Motion tab, in order.
    fn rows() -> Vec<String> {
        let mut rows = Vec::new();
        for title in [topics::TOP_SPEED.title, topics::ACCELERATION.title] {
            rows.extend(AXES.iter().map(|a| format!("{title} {a}")));
        }
        rows.push(topics::JUNCTION.title.to_string());
        rows.push(topics::FASTEST_FEED.title.to_string());
        rows
    }

    /// How many number fields are drawn.
    fn fields(h: &Harness<'_, Machine>) -> usize {
        h.query_all_by_role(Role::SpinButton).count()
    }

    /// Open Start from… and choose `kind`, by its line's name.
    fn start_from<S>(h: &mut Harness<'_, S>, kind: &str) {
        h.get_by_label("Start from…").click();
        h.run();
        h.run();
        h.get_by_label(kind).click();
        h.run();
        h.run();
    }

    /// A machine that says nothing of how it moves shows every row, each
    /// saying "not set", and no field to type a figure into.
    #[test]
    fn not_said_shows_the_rows_and_no_fields() {
        let h = motion_tab(Machine::default());
        for row in rows() {
            h.get_by_label(&row);
        }
        assert_eq!(fields(&h), 0, "no figure to type into");
        assert_eq!(
            h.query_all_by_label(NOT_SET).count(),
            8,
            "the seven figures and the fastest feed"
        );
        assert!(h.query_by_label(CLEAR_MOTION).is_none());
    }

    /// Start from… lists every kind with its figures; each chosen puts its
    /// figures, exactly, in every row, the first row's × taking them out.
    #[test]
    fn starting_from_a_kind_fills_every_row() {
        let mut h = motion_tab(Machine::default());
        for kind in camcraft_session::motion_kinds() {
            start_from(&mut h, kind.name);
            assert_eq!(h.state().motion, Some(kind.motion), "{}", kind.name);
            assert_eq!(fields(&h), 7, "{}: a field a figure", kind.name);
            assert!(
                h.query_by_label_contains(&format!("These are the numbers of “{}”", kind.name))
                    .is_some(),
                "says whose they are"
            );
            h.get_by_label(CLEAR_MOTION).click();
            h.run();
            h.run();
            assert_eq!(h.state().motion, None);
            assert_eq!(fields(&h), 0);
        }
        // The menu's lines, read at a glance: the fast gantry's, across then
        // in Z.
        let fast = camcraft_session::motion_kinds()[2];
        assert_eq!(
            figures_of(Measure::Metric, &fast),
            ["15,240 / 7,620".to_string(), "700 / 700".to_string()]
        );
        assert_eq!(
            figures_of(Measure::Imperial, &fast),
            ["600 / 300".to_string(), "27.6 / 27.6".to_string()]
        );
    }

    /// How many lines of text say what a figure must be.
    fn must_be(h: &Harness<'_, Machine>) -> usize {
        h.query_all_by(|n| {
            n.role() == Role::Label && n.value().is_some_and(|v| v.contains("must be"))
        })
        .count()
    }

    /// A figure the machine cannot have is said over the tabs and under its
    /// row; so is a fastest feed of nought.
    #[test]
    fn a_fault_shows_at_its_row() {
        let mut motion = camcraft_session::motion_kinds()[1].motion;
        motion.acceleration[1] = 0.0;
        let h = motion_tab(Machine {
            motion: Some(motion),
            ..Machine::default()
        });
        assert!(
            h.query_by_label_contains("its Y acceleration must be above zero")
                .is_some(),
            "said over the tabs"
        );
        // Over the tabs, and under its row in the field's own words.
        assert!(must_be(&h) >= 2, "said under its row");
        let h = motion_tab(Machine {
            fastest_feed: Some(0.0),
            ..Machine::default()
        });
        assert!(
            h.query_by_label_contains("its fastest feed must be above zero")
                .is_some()
        );
        assert!(must_be(&h) >= 2);
    }

    /// Tab goes through every field and Start from…; Space opens it, Down
    /// goes to a kind and Enter takes it; Escape closes it taking nothing.
    #[test]
    fn the_motion_tab_is_worked_by_the_keyboard() {
        let mut h = motion_tab(Machine::default());
        // Into the tab's rows, from nothing.
        h.key_press(egui::Key::Escape);
        h.run();
        let focused = |h: &Harness<'_, Machine>| {
            h.query_all_by(|n| n.is_focused())
                .map(|n| n.accesskit_node().label().unwrap_or_default().to_string())
                .next()
        };
        let tab_to = |h: &mut Harness<'_, Machine>, label: &str| {
            for _ in 0..40 {
                h.key_press(egui::Key::Tab);
                h.run();
                if focused(h).as_deref() == Some(label) {
                    return true;
                }
            }
            false
        };
        assert!(tab_to(&mut h, "Start from…"));
        h.key_press(egui::Key::Space);
        h.run();
        h.run();
        let kinds = camcraft_session::motion_kinds();
        assert!(
            h.query_by_label(kinds[0].name).is_some(),
            "the menu is open"
        );
        h.key_press(egui::Key::Escape);
        h.run();
        h.run();
        assert!(
            h.query_by_label(kinds[0].name).is_none(),
            "Escape closes it"
        );
        assert_eq!(h.state().motion, None, "taking nothing");

        assert!(tab_to(&mut h, "Start from…"));
        h.key_press(egui::Key::Enter);
        h.run();
        h.run();
        h.key_press(egui::Key::ArrowDown);
        h.run();
        h.run();
        assert_eq!(
            focused(&h).as_deref(),
            Some(kinds[0].name),
            "on the first kind"
        );
        h.key_press(egui::Key::ArrowDown);
        h.run();
        h.run();
        assert_eq!(focused(&h).as_deref(), Some(kinds[1].name));
        h.key_press(egui::Key::Enter);
        h.run();
        h.run();
        assert_eq!(h.state().motion, Some(kinds[1].motion));

        // Every field of the figures, and the fastest feed's words, reached.
        let mut seen = Vec::new();
        for _ in 0..40 {
            h.key_press(egui::Key::Tab);
            h.run();
            if let Some(n) = h.query_all_by(|n| n.is_focused()).next() {
                seen.push(n.accesskit_node().role());
            }
        }
        let fields = seen.iter().filter(|r| **r == Role::SpinButton).count();
        assert!(fields >= 7, "{seen:?}");
        assert_eq!(
            h.state().motion,
            Some(kinds[1].motion),
            "Tab changes nothing"
        );
    }

    /// In the machine library, starting from a kind is one step to undo, and
    /// taking the figures out is another.
    #[test]
    fn starting_and_clearing_are_each_one_undo() {
        use crate::machines::MachineManager;
        let path = std::env::temp_dir()
            .join(format!("camcraft-motion-undo-{}", std::process::id()))
            .join("machines.toml");
        let _ = std::fs::remove_file(&path);
        let mut manager = MachineManager::with_library(path);
        manager.show_for_snapshot("router", Machine::default());
        let mut fonts = false;
        let mut h = Harness::builder()
            .with_size(egui::vec2(1080.0, 800.0))
            .build_ui_state(
                move |ui, m: &mut MachineManager| {
                    if !fonts {
                        theme::apply(ui.ctx());
                        fonts = true;
                        return;
                    }
                    m.ui(ui, None);
                },
                manager,
            );
        h.run();
        h.get_by_label("Motion").click();
        h.run();
        let kind = camcraft_session::motion_kinds()[3];
        let motion =
            |h: &Harness<'_, MachineManager>| h.state().library_for_snapshot()["router"].motion;
        start_from(&mut h, kind.name);
        assert_eq!(motion(&h), Some(kind.motion));
        h.get_by_label(CLEAR_MOTION).click();
        h.run();
        h.run();
        assert_eq!(motion(&h), None);
        h.get_by_label("Undo").click();
        h.run();
        h.run();
        assert_eq!(
            motion(&h),
            Some(kind.motion),
            "the figures back, all of them"
        );
        h.get_by_label("Undo").click();
        h.run();
        h.run();
        assert_eq!(motion(&h), None, "before it was started");
    }
}
