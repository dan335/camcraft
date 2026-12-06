//! The fields of one machine, drawn and edited, as the machine library edits
//! its machines, and the card of how a machine moves among them: the only
//! place a machine is edited, which every job that has it follows.
//!
//! The fields are on tabs, as a tool's are: what it is, its nose with a
//! drawing of it holding a bit, and how it moves. A tab with something wrong on
//! it carries a red dot.

use camcraft_core::job::{Machine, MachineFault, Motion, ToolKind, ToolSpec};
use eframe::egui;

use crate::help::Help;
use crate::help::topics::machine as topics;
use crate::tools::drawing::paint_tool;
use crate::tools::editor::segments;
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::widgets::{self, Icon, Size, Tab, Variant, form, hint};

/// The tabs, in order.
const GENERAL: usize = 0;
const NOSE: usize = 1;
const MOTION: usize = 2;

/// How wide the drawing of the nose is, beside its segments.
const PICTURE: f32 = 280.0;

/// Every field of `machine`, on tabs, edited in place, lengths shown in `m`
/// and kept in millimetres. `system` are the machines whose noses a nose can
/// start from. A machine that is not `editable` shows its fields greyed, its
/// tabs still to look through. Whether a profile file was asked for, for its
/// post.
pub fn machine_fields(
    ui: &mut egui::Ui,
    machine: &mut Machine,
    system: &[(&str, Machine)],
    m: Measure,
    editable: bool,
) -> bool {
    let mut profile = false;
    let fault = machine.fault();
    let tabs = [
        Tab::new("General"),
        Tab::new("Nose")
            .count(machine.nose.len())
            .flagged(matches!(fault, Some(MachineFault::Nose(_)))),
        Tab::new("Motion").flagged(matches!(fault, Some(MachineFault::Motion(_)))),
    ];
    let page = widgets::remembered_tabs(ui, ui.id().with("machine-page"), &tabs, GENERAL, None);
    if let Some(fault) = fault {
        widgets::error(ui, &format!("Not kept until fixed: {fault}."));
        ui.add_space(theme::SPACE_3);
    }
    ui.add_enabled_ui(editable, |ui| match page {
        NOSE => nose(ui, machine, system, m),
        MOTION => motion_card(
            ui,
            m,
            &mut machine.motion,
            "Every job it is chosen for follows these.",
        ),
        _ => profile = general(ui, machine),
    });
    profile
}

/// What the machine is, and its post. Whether a profile file was asked for.
fn general(ui: &mut egui::Ui, machine: &mut Machine) -> bool {
    let mut profile = false;
    form(ui, "machine-general", |ui| {
        widgets::row(ui, &topics::POST, |ui| {
            let builtin: Vec<String> = camcraft_session::builtin_posts()
                .map(str::to_string)
                .collect();
            let file = !builtin
                .iter()
                .any(|b| b.eq_ignore_ascii_case(&machine.post));
            widgets::select(ui, "post", &mut machine.post, &builtin, String::clone);
            if widgets::button(ui, Variant::Secondary, Size::Sm, None, "File…")
                .on_hover_text("a machine profile of your own")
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
                egui::TextEdit::singleline(&mut machine.description)
                    .hint_text("e.g. a 4 by 4 ft router, 80 mm spindle")
                    .desired_width(360.0),
            );
        });
        widgets::row(ui, &topics::SPINDLE, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut machine.spindle)
                    .hint_text("e.g. ER20")
                    .desired_width(160.0),
            );
        });
        widgets::row(ui, &topics::HOLDERS, |ui| {
            ui.checkbox(
                &mut machine.holders,
                "its tools sit in holders of their own, as on a tool changer",
            );
        });
    });
    ui.add_space(theme::SPACE_5);
    hint(
        ui,
        "A setup cut on this machine takes a copy of it into its job: a change here \
         reaches a job when the machine is chosen for it again.",
    );
    profile
}

/// The nose: a drawing of it holding a bit, beside its segments.
fn nose(ui: &mut egui::Ui, machine: &mut Machine, system: &[(&str, Machine)], m: Measure) {
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(PICTURE);
            let (bit, said) = scale_bit(m, machine);
            paint_tool(ui, &bit, Some(machine), m);
            ui.add_space(theme::SPACE_2);
            ui.label(
                egui::RichText::new(said)
                    .size(theme::TEXT_SM)
                    .color(theme::egui_color(theme::text_4())),
            );
        });
        ui.add_space(theme::SPACE_6);
        ui.vertical(|ui| {
            segments(
                ui,
                ("nose-segments", "Nose segments", &topics::NOSE_SEGMENT),
                &mut machine.nose,
                m,
                |ui, nose| start_nose(ui, nose, system),
            );
            ui.add_space(theme::SPACE_4);
            hint(
                ui,
                match (machine.holders, machine.nose.is_empty()) {
                    (true, true) => {
                        "None yet: each tool's holder is checked, and nothing above it. \
                         Start from a System spindle's, or add segments from the holder's \
                         gauge line up."
                    }
                    (true, false) => {
                        "From the holder's gauge line upward: the spindle's nose, then its \
                         body. It stands on each tool's holder."
                    }
                    (false, true) => {
                        "None yet: a tool without a holder is checked with nothing above \
                         its shank. Start from a System machine's, or add segments from the \
                         nut's face up."
                    }
                    (false, false) => {
                        "From the face the bit comes out of upward: the collet nut, then the \
                         spindle's body."
                    }
                },
            );
        });
    });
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
    .on_hover_text("a System machine's nose, in place of this one, to change here");
}

/// The bit a nose is drawn holding, for scale, and what the drawing says of it:
/// a quarter-inch bit an inch out in inches, a 6 mm bit 25 mm out in
/// millimetres. On a tool changer it is in the first built-in holder for its
/// spindle's taper, where there is one.
fn scale_bit(m: Measure, machine: &Machine) -> (ToolSpec, String) {
    let (diameter, stickout, bit) = match m {
        Measure::Metric => (6.0, 25.0, "a 6 mm bit 25 mm out"),
        Measure::Imperial => (6.35, 25.4, "a 1/4 in bit 1 in out"),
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
        (Some(h), _) => format!("Drawn holding {bit} of the holder {}, for scale.", h.name),
        (None, true) => format!("Drawn holding {bit}, in no holder: none built in fits it."),
        (None, false) => format!("Drawn holding {bit}, for scale."),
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

/// How a machine moves, `motion`, shown in `m`'s units: none until a kind of
/// machine is picked to start from, each kind laid out with its examples, its
/// figures and where they come from, to compare; then its figures to edit,
/// and a button to take them away again. `note` ends it, saying who shares the
/// figures, before where better ones come from.
pub fn motion_card(ui: &mut egui::Ui, m: Measure, motion: &mut Option<Motion>, note: &str) {
    let mut clear = false;
    let given_now = motion.is_some();
    let kinds = camcraft_session::motion_kinds();
    widgets::card(
        ui,
        Some(topics::MOTION.title),
        |ui| {
            if given_now {
                clear = widgets::icon_button(ui, Icon::X, "say nothing of how it moves").clicked();
            }
        },
        |ui| {
            let Some(given) = motion.as_mut() else {
                hint(
                    ui,
                    "Not said: times are length over feed. Start from the kind of machine \
                     most like yours, then put in its own figures.",
                )
                .help(&topics::MOTION);
                ui.add_space(theme::SPACE_3);
                if let Some(kind) = pick_kind(ui, m, &kinds) {
                    *motion = Some(kind.motion);
                }
                return;
            };
            // The kind the figures are still those of, if any.
            let started = kinds.iter().find(|k| k.motion == *given).map(|k| k.name);
            // An axis a row, so the panel keeps its width.
            form(ui, "motion", |ui| {
                for (axis, v) in ["X", "Y", "Z"].iter().zip(&mut given.top_speed) {
                    let label = format!("{} {axis}", topics::TOP_SPEED.title);
                    widgets::row_as(ui, &label, &topics::TOP_SPEED, |ui| {
                        m.feed_field(ui, v, 100_000.0)
                    });
                }
                for (axis, v) in ["X", "Y", "Z"].iter().zip(&mut given.acceleration) {
                    let label = format!("{} {axis}", topics::ACCELERATION.title);
                    widgets::row_as(ui, &label, &topics::ACCELERATION, |ui| {
                        m.acceleration_field(ui, v)
                    });
                }
                widgets::row(ui, &topics::JUNCTION, |ui| {
                    m.small_length_field(ui, &mut given.junction_deviation, 1.0)
                });
            });
            ui.add_space(theme::SPACE_2);
            // Whose figures these are, then where better ones come from.
            let start = match started {
                Some(kind) => format!(
                    "Started from “{kind}”: a start, not your machine. Put in its own top \
                     speeds and accelerations from its controller's axis settings; a timed \
                     run of it fits them better."
                ),
                None => "Its controller's axis settings are a start; a timed run of the \
                         machine fits them better."
                    .to_string(),
            };
            hint(ui, format!("{note} {start}").trim());
        },
    );
    if clear {
        *motion = None;
    }
}

/// The width from which the kinds stand two to a row, to be compared without
/// scrolling; in a narrower panel they stand one above another.
const TWO_KINDS: f32 = 640.0;

/// The kinds of machine to start a motion from, each in a box of its own
/// with its examples, its figures in `m`'s units and where they come from,
/// lightest first, two to a row where there is room, and a button to start
/// from it. The one picked, if one was.
fn pick_kind<'k>(
    ui: &mut egui::Ui,
    m: Measure,
    kinds: &'k [camcraft_session::MotionKind],
) -> Option<&'k camcraft_session::MotionKind> {
    let mut picked = None;
    let per_row = if ui.available_width() >= TWO_KINDS {
        2
    } else {
        1
    };
    for (row, pair) in kinds.chunks(per_row).enumerate() {
        if row > 0 {
            ui.add_space(theme::SPACE_3);
        }
        ui.columns(per_row, |columns| {
            for ((j, kind), column) in pair.iter().enumerate().zip(columns.iter_mut()) {
                if kind_box(column, m, row * per_row + j, kind) {
                    picked = Some(kind);
                }
            }
        });
    }
    picked
}

/// Kind `i`, `kind`, in a box: its name, its examples, its figures, where
/// they come from, and a button to start from it, which says if it was
/// clicked.
fn kind_box(ui: &mut egui::Ui, m: Measure, i: usize, kind: &camcraft_session::MotionKind) -> bool {
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, theme::egui_color(theme::border())))
        .corner_radius(theme::RADIUS_SM)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Ragged on the right: a column's justified layout would spread a
            // wrapped line's words across it.
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                kind_box_body(ui, m, i, kind)
            })
            .inner
        })
        .inner
}

/// What [`kind_box`] holds, laid out down it.
fn kind_box_body(
    ui: &mut egui::Ui,
    m: Measure,
    i: usize,
    kind: &camcraft_session::MotionKind,
) -> bool {
    ui.spacing_mut().item_spacing.y = theme::SPACE_2;
    ui.add(
        egui::Label::new(
            widgets::medium(kind.name, theme::TEXT_BASE).color(theme::egui_color(theme::text_1())),
        )
        .wrap(),
    );
    hint(ui, kind.examples);
    ui.add_space(theme::SPACE_1);
    kind_figures(ui, m, i, &kind.motion);
    ui.add_space(theme::SPACE_1);
    ui.add(
        egui::Label::new(
            egui::RichText::new(kind.source)
                .size(theme::TEXT_SM)
                .color(theme::egui_color(theme::text_4())),
        )
        .wrap(),
    );
    ui.add_space(theme::SPACE_2);
    widgets::button(ui, Variant::Secondary, Size::Sm, None, "Start from these")
        .on_hover_text(format!("start from the figures of “{}”", kind.name))
        .clicked()
}

/// A kind's figures in a small table: top speed and acceleration across, X
/// and Y, and in Z, in `m`'s units.
fn kind_figures(ui: &mut egui::Ui, m: Measure, i: usize, motion: &Motion) {
    let accel = |a: f64| match m {
        Measure::Metric => format!("{a:.0} {}", m.acceleration_unit()),
        Measure::Imperial => format!("{:.1} {}", m.show(a), m.acceleration_unit()),
    };
    let speed = |v: f64| format!("{} {}", m.speed_number(v), m.feed_unit());
    let value = |text: String| {
        widgets::mono(text, theme::TEXT_SM).color(theme::egui_color(theme::text_2()))
    };
    egui::Grid::new(("motion-kind", i))
        .num_columns(3)
        .spacing([theme::SPACE_4, theme::SPACE_1])
        .show(ui, |ui| {
            ui.label("");
            widgets::key_label(ui, topics::TOP_SPEED.title);
            widgets::key_label(ui, topics::ACCELERATION.title);
            ui.end_row();
            // Every kind is as quick in X as in Y.
            widgets::key_label(ui, "Across");
            ui.label(value(speed(motion.top_speed[0])));
            ui.label(value(accel(motion.acceleration[0])));
            ui.end_row();
            widgets::key_label(ui, "Z");
            ui.label(value(speed(motion.top_speed[2])));
            ui.label(value(accel(motion.acceleration[2])));
            ui.end_row();
        });
}

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    /// A machine that does not say how it moves gains no figures until a
    /// kind of machine is picked to start from; then it has that kind's, to
    /// edit, and the cross takes them away again.
    #[test]
    fn motion_starts_only_from_a_kind_picked() {
        let mut fonts = false;
        // Tall enough for every kind to be in sight, to be clicked.
        let mut h = Harness::builder()
            .with_size(egui::vec2(480.0, 1400.0))
            .build_ui_state(
                move |ui, given: &mut Option<Motion>| {
                    if !fonts {
                        theme::apply(ui.ctx());
                        fonts = true;
                        return;
                    }
                    motion_card(ui, Measure::Metric, given, "");
                },
                None,
            );
        h.run();
        assert_eq!(*h.state(), None, "nothing is invented");
        let kinds = camcraft_session::motion_kinds();
        for (i, kind) in kinds.iter().enumerate() {
            // Each kind is laid out to compare, with a button of its own.
            h.get_by_label(kind.name);
            h.get_all_by_label("Start from these")
                .nth(i)
                .unwrap()
                .click();
            h.run();
            assert_eq!(
                *h.state(),
                Some(kind.motion),
                "exactly {}'s figures",
                kind.name
            );
            h.get_by_label("say nothing of how it moves").click();
            h.run();
            assert_eq!(*h.state(), None);
        }
    }
}
