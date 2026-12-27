//! What the tool does under the playhead, in the panel on the right while
//! the setup is played back (its Info tab, and at the top of the Analyze
//! tab): which operation and tool, the kind of move and which it is, how fast
//! the machine goes, the chip against its bit's window, in a metal the power
//! it asks of the spindle and how far it bends the tool (decision 0083), how
//! deep and wide it cuts, what it takes a minute, the time, where the tool
//! is, and what the checks found at the move ([decision 0056]). Nothing of it is drawn over
//! the view, where it hid what it spoke of.
//!
//! The figures are worked out here, as text, from the move the playhead is on
//! ([`figures`]), so what the panel says can be tested without drawing it.
//! Every row keeps its place whether the tool is in air or cutting, so the
//! panel does not jump as it plays.
//!
//! [decision 0056]: ../../../../docs/decisions/0056-what-the-tool-did-in-the-app.md

use camcraft_job::MaterialKind;
use camcraft_job::chip_window::State;
use camcraft_toolpath::load::power::Law;
use camcraft_toolpath::load::{Unknown, chip_known};
use eframe::egui;

use camcraft_session::checks::{Finding, Level};

use super::checks_window::finding;
use crate::document::{SetupState, playing_back};
use crate::playback::{finding_segment, thousands};
use camcraft_ui::help::Help;
use camcraft_ui::help::topics::app;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets;
use camcraft_view::roles;
use camcraft_view::scene::{Contact, OpSpan, Playhead, Scene, Segment, clock};
use camcraft_view::shading::ColorBy;

/// A class of the chip's gauge, and its colour: [`ColorBy::Chip`]'s, from
/// thin to thick.
const GAUGE: [(State, u8); 3] = [(State::Below, 2), (State::Inside, 3), (State::Above, 4)];

/// What the chip on a move comes to, as the panel says it.
#[derive(Debug, Clone, PartialEq)]
pub enum ChipFigure {
    /// The move is in air.
    InAir,
    /// No chip: why.
    None(String),
    /// Its largest chip against the window, and where most of its time in
    /// material falls, with each state's share of that time.
    Chip {
        text: String,
        state: Option<State>,
        shares: [f64; 3],
    },
}

/// What a move asks of the spindle and the tool, in a metal, as the panel
/// says it: each `None` where there is nothing to say, in air.
#[derive(Debug, Clone, PartialEq)]
pub struct PowerFigure {
    /// The power, its torque and its share of the spindle's, or why there
    /// is none.
    pub power: Option<String>,
    /// How far it bends the tool at the tip, or why it does not.
    pub bend: Option<String>,
}

/// What the panel says of one move, as text.
#[derive(Debug, Clone, PartialEq)]
pub struct Figures {
    /// Its operation.
    pub operation: String,
    /// Its tool's name and diameter: `None` where the operation names none.
    pub tool: Option<String>,
    /// What the stock is made of, whose window the chip is held to, and
    /// whether that is taken because the stock does not say.
    pub material: String,
    /// Which move it is, of how many.
    pub step: String,
    /// Where the tool is.
    pub position: String,
    /// The kind of move, and its colour.
    pub kind: (String, [u8; 3]),
    /// The speed reached, of the set feed.
    pub speed: String,
    /// The chip.
    pub chip: ChipFigure,
    /// What it asks of the spindle and the tool: `None` where the stock is
    /// not a metal, and the rows are left out.
    pub power: Option<PowerFigure>,
    /// How deep and how wide it cuts: `None` in air or where not read.
    pub cut: Option<String>,
    /// What it takes a minute: `None` in air or where not read.
    pub removal: Option<String>,
    /// Where the playhead is in the program, of all of it, and on what.
    pub time: String,
}

/// The move the playhead is on: the one under way, or at the end, the last.
pub fn under(scene: &Scene, at: Playhead) -> Option<usize> {
    let index = if at.shown < scene.segments.len() {
        at.shown
    } else {
        at.shown.checked_sub(1)?
    };
    (index < scene.segments.len()).then_some(index)
}

/// `role`'s name, as the panel starts it: with a capital.
fn capital(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// What the panel says of the move the playhead is on, at `at` in `scene`,
/// in `m`'s units: `None` before the program has a move.
pub fn figures(scene: &Scene, at: Playhead, m: Measure) -> Option<Figures> {
    let index = under(scene, at)?;
    let s = scene.segments.get(index)?;
    let op = scene.ops.get(s.op as usize)?;
    let cut = &s.cut;
    let unit = m.feed_unit();
    let speed = match (s.feed, cut.reached) {
        (Some(f), Some(r)) => format!(
            "{} of {} {unit}",
            m.speed_number(f64::from(r)),
            m.speed_number(f)
        ),
        (Some(f), None) => format!("{} {unit} set", m.speed_number(f)),
        (None, Some(r)) => format!("{} {unit}, rapid", m.speed_number(f64::from(r))),
        (None, None) => "rapid".into(),
    };
    let time = format!(
        "{} of {}, {}",
        clock(scene.time_of(at)),
        clock(scene.total_time()),
        match &scene.machine {
            Some(name) => format!("on machine '{name}'"),
            None => "at the set feeds".into(),
        }
    );
    let (cut_text, removal) = match cut.contact {
        Contact::Material => (Some(depth_and_width(s, op, m)), removal(scene, index, m)),
        Contact::Air | Contact::Unread => (None, None),
    };
    let tool = op
        .tool
        .as_ref()
        .map(|t| format!("{t}, {} across", m.length_trimmed(op.diameter)));
    let at_tool = scene.cutter_at(at).map_or(s.b, |(_, p)| p);
    Some(Figures {
        operation: op.name.clone(),
        tool,
        material: material(scene, op),
        step: format!(
            "{} of {}",
            thousands(index + 1),
            thousands(scene.segments.len())
        ),
        position: format!(
            "X{} Y{} Z{} {}",
            m.number(at_tool.x, 2),
            m.number(at_tool.y, 2),
            m.number(at_tool.z, 2),
            m.unit()
        ),
        kind: (capital(roles::role_name(s.role)), roles::role_srgb(s.role)),
        speed,
        chip: chip(s, op, m),
        power: Law::of(scene.material).map(|_| power(s, op, m)),
        cut: cut_text,
        removal,
        time,
    })
}

/// What the stock is made of, as the panel says it, `op`'s chips held to its
/// window: a steel by its grade, and what was taken where the stock's or the
/// tool's material is not set.
fn material(scene: &Scene, op: &OpSpan) -> String {
    let Some(m) = scene.material else {
        return format!(
            "{}, because the stock's material is not set",
            MaterialKind::Hardwood.name()
        );
    };
    let mut text = m.name().to_string();
    if m.grade.is_none() && m.grade_taken().is_some() {
        text.push_str(", because the stock's grade is not set");
    }
    if let Some(Ok(c)) = &op.chips
        && let Some(tool) = c.window.tool.filter(|_| c.tool_assumed)
    {
        text.push_str(&format!(
            ". The tool is taken as {}, because its material is not set",
            tool.name()
        ));
    }
    text
}

/// How deep and wide move `s` of `op` cuts: `9.8 mm deep, 19% of the bit wide`,
/// or `full width`, or where its side met nothing, its end only.
fn depth_and_width(s: &Segment, op: &OpSpan, m: Measure) -> String {
    let cut = &s.cut;
    let deep = format!("{} deep", m.length(f64::from(cut.depth), 1));
    if cut.full_width() {
        return format!("{deep}, full width");
    }
    if cut.arc <= 0.0 || op.diameter <= 0.0 {
        return format!("{deep}, its end only");
    }
    format!("{deep}, {:.0}% of the bit wide", 100.0 * cut.width())
}

/// What move `index` of `scene` takes a minute: its stretch's rate, what
/// the simulation took over a quarter second of cutting at least, over how
/// long that takes.
fn removal(scene: &Scene, index: usize, m: Measure) -> Option<String> {
    let s = scene.segments.get(index)?;
    let rate = f64::from(s.cut.rate);
    if rate <= 0.0 {
        return Some("nothing".into());
    }
    Some(m.removal(rate))
}

/// A fed move shorter than this, in millimetres, takes too little to read a
/// chip from: the run reads what is ahead of the tool along a move, and a
/// step of a micron, or none, has nothing ahead, though the tool stands in
/// the material.
const TOO_SHORT: f64 = 0.01;

/// The chip on move `s` of `op`, as the panel says it.
fn chip(s: &Segment, op: &OpSpan, m: Measure) -> ChipFigure {
    let cut = &s.cut;
    match cut.contact {
        // Not in air: in the material or not, it takes nothing.
        Contact::Air if s.feed.is_some() && s.a.distance(s.b) < TOO_SHORT => {
            let along = s.a.distance(s.b);
            let moves = if m.number(along, 3) == m.number(0.0, 3) {
                "it does not move".to_string()
            } else {
                format!("it moves {}", m.length(along, 3))
            };
            return ChipFigure::None(format!("none, because {moves}, which is too little to cut"));
        }
        Contact::Air => return ChipFigure::InAir,
        Contact::Unread => return ChipFigure::None("not read on this run".into()),
        Contact::Material => {}
    }
    let chips = match &op.chips {
        None => return ChipFigure::None("not read on this run".into()),
        Some(Err(Unknown::Flutes)) => {
            return ChipFigure::None("none, because the tool's flutes are not set".into());
        }
        Some(Err(Unknown::Spindle)) => {
            return ChipFigure::None("none, because the operation has no spindle speed".into());
        }
        Some(Err(Unknown::Window(kind))) => {
            return ChipFigure::None(format!(
                "not measured, because there is no chip chart for {}",
                kind.name()
            ));
        }
        Some(Ok(c)) => c,
    };
    let Some(h) = cut.chip.map(f64::from) else {
        return ChipFigure::None("none worked out".into());
    };
    let w = chips.window;
    let depth = f64::from(cut.depth);
    let state = cut.state();
    let word = |s: State| match s {
        State::Below => "under",
        State::Inside => "in",
        State::Above => "over",
    };
    let (least, most) = (w.least, w.most_at(depth));
    // To as many places as tell the chip from the window's ends, from the
    // thousandth: a chip under a bound by more than it is known to is never
    // printed as the bound.
    let places = (3..=6)
        .find(|&d| m.number(h, d) != m.number(least, d) && m.number(h, d) != m.number(most, d))
        .unwrap_or(3);
    let window = format!("{} to {}", m.number(least, places), m.number(most, places));
    let chip = m.length(h, places);
    // The largest chip's own place, known to within half a 255th of itself
    // at least, as each sample's is.
    let own = w.state(h, depth, chip_known(h));
    let text = match state {
        Some(s) if s == own => format!("{chip}, {} {window}", word(s)),
        Some(s) => format!("up to {chip}, mostly {} {window}", word(s)),
        None => format!("{chip}, window {window}"),
    };
    let all = cut.seconds_in_material();
    let shares = cut
        .by_state
        .map(|v| if all > 0.0 { f64::from(v) / all } else { 0.0 });
    ChipFigure::Chip {
        text,
        state,
        shares,
    }
}

/// What move `s` of `op` asks of the spindle and the tool, in a metal:
/// `1.07 kW, 1.26 N·m, 27% of the spindle`, and `0.042 mm at the tip`.
fn power(s: &Segment, op: &OpSpan, m: Measure) -> PowerFigure {
    let cut = &s.cut;
    let none = |why: &str| PowerFigure {
        power: Some(why.into()),
        bend: None,
    };
    match cut.contact {
        Contact::Air => {
            return PowerFigure {
                power: None,
                bend: None,
            };
        }
        Contact::Unread => return none("not read on this run"),
        Contact::Material => {}
    }
    let p = match &op.power {
        None => return none("not read on this run"),
        Some(Err(Unknown::Flutes)) => return none("none, because the tool's flutes are not set"),
        Some(Err(Unknown::Spindle)) => {
            return none("none, because the operation has no spindle speed");
        }
        Some(Err(Unknown::Window(_))) => return none("none worked out"),
        Some(Ok(p)) => p,
    };
    let Some(kw) = cut.power.map(f64::from) else {
        return none("its end alone, not worked out");
    };
    let mut text = format!("{kw:.2} kW, {:.2} N·m", p.torque(kw));
    if let Some(share) = p.share(kw) {
        text.push_str(&format!(", {:.0}% of the spindle", 100.0 * share));
    }
    let bend = match cut.bend.map(f64::from) {
        Some(b) if b > 0.0 => format!("{} at the tip", m.length(b, 3)),
        _ => "none, straight down".into(),
    };
    PowerFigure {
        power: Some(text),
        bend: Some(bend),
    }
}

/// The moves whose findings are where the tool is at `at`: the one under
/// way, and where the playhead stands at a move's end, as going to a finding
/// leaves it, that move too, since a finding at a move is at its end.
pub fn found_moves(scene: &Scene, at: Playhead) -> [Option<usize>; 2] {
    let under_way = under(scene, at);
    let ended = at
        .shown
        .checked_sub(1)
        .filter(|_| at.fraction <= 0.0)
        .filter(|&i| Some(i) != under_way);
    [under_way, ended]
}

/// What the checks found at `moves` of the setup's last run, passes left
/// out.
fn findings_at(state: &SetupState, moves: [Option<usize>; 2]) -> Vec<&Finding> {
    let Some(ran) = &state.ran else {
        return Vec::new();
    };
    ran.ran
        .checks
        .groups
        .iter()
        .flat_map(|g| g.findings.iter().map(move |f| (g, f)))
        .filter(|(g, f)| {
            f.level != Level::Pass
                && finding_segment(&ran.scene, g.op, f).is_some_and(|i| moves.contains(&Some(i)))
        })
        .map(|(_, f)| f)
        .collect()
}

/// What the tool does under the playhead, while the setup is simulated,
/// Simulate `on`: a label and its figure to a row, each row in its place
/// whatever the move.
pub fn info(ui: &mut egui::Ui, state: &SetupState, m: Measure, on: bool) {
    if !playing_back(state, on) {
        return;
    }
    let Some(ran) = &state.ran else {
        return;
    };
    let Some(f) = figures(&ran.scene, state.view.at, m) else {
        ui.label(widgets::hint_text("Nothing under the playhead yet."));
        return;
    };
    let found = findings_at(state, found_moves(&ran.scene, state.view.at));
    rows(ui, &f, found.len());
    // Last, so that a move with some moves nothing above them.
    for f in found {
        ui.add_space(theme::SPACE_2);
        finding(ui, None, f, false);
    }
}

/// The rows: a label and its figure each, and how many findings the checks
/// made at the move.
fn rows(ui: &mut egui::Ui, f: &Figures, found: usize) {
    let value =
        |text: &str| widgets::mono(text, theme::TEXT_SM).color(theme::egui_color(theme::text_1()));
    let blank = || widgets::mono("—", theme::TEXT_SM).color(theme::egui_color(theme::text_4()));
    let label = |ui: &mut egui::Ui, text: &str| {
        ui.label(
            egui::RichText::new(text)
                .size(theme::TEXT_XS)
                .color(theme::egui_color(theme::text_3())),
        )
    };
    egui::Grid::new("playback-info-grid")
        .num_columns(2)
        .spacing(egui::vec2(theme::SPACE_4, theme::ROW_GAP))
        .min_col_width(60.0)
        .show(ui, |ui| {
            label(ui, "operation").help(&app::READ_OPERATION);
            ui.add(egui::Label::new(value(&f.operation)).truncate());
            ui.end_row();

            label(ui, "tool").help(&app::READ_TOOL);
            match &f.tool {
                Some(text) => ui.add(egui::Label::new(value(text)).truncate()),
                None => ui.label(blank()),
            };
            ui.end_row();

            label(ui, "move").help(&app::READ_MOVE);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::SPACE_3;
                let (kind, color) = &f.kind;
                ui.label(
                    egui::RichText::new(kind)
                        .size(theme::TEXT_BASE)
                        .strong()
                        .color(theme::egui_color(*color)),
                );
                ui.label(
                    widgets::mono(&f.step, theme::TEXT_XS)
                        .color(theme::egui_color(theme::text_3())),
                );
            });
            ui.end_row();

            label(ui, "speed").help(&app::READ_SPEED);
            ui.label(value(&f.speed));
            ui.end_row();

            // Two lines whatever the move, the chip on the first and where it
            // stands against the window on the second, so that a chip whose
            // line would wrap, in air, or none, moves nothing below it.
            label(ui, "chip").help(&app::READ_CHIP);
            ui.vertical(|ui| {
                match &f.chip {
                    ChipFigure::InAir => {
                        ui.label(
                            widgets::mono("in air", theme::TEXT_SM)
                                .color(theme::egui_color(theme::text_3())),
                        );
                    }
                    ChipFigure::None(why) => {
                        ui.add(
                            egui::Label::new(widgets::hint_text(why).size(theme::TEXT_SM)).wrap(),
                        );
                    }
                    ChipFigure::Chip {
                        text,
                        state,
                        shares,
                    } => {
                        let (chip, against) = text.split_once(", ").unwrap_or((text, ""));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = theme::SPACE_3;
                            gauge(ui, *state, *shares);
                            ui.label(value(chip));
                        });
                        ui.label(value(against));
                        return;
                    }
                }
                ui.label(value(" "));
            });
            ui.end_row();

            label(ui, "material").help(&app::READ_MATERIAL);
            ui.add(egui::Label::new(value(&f.material)).truncate());
            ui.end_row();

            // In a metal only, so a job in wood reads as it always has.
            if let Some(p) = &f.power {
                label(ui, "power").help(&app::READ_POWER);
                match &p.power {
                    Some(text) => ui.add(egui::Label::new(value(text)).truncate()),
                    None => ui.label(blank()),
                };
                ui.end_row();

                label(ui, "bend").help(&app::READ_BEND);
                match &p.bend {
                    Some(text) => ui.label(value(text)),
                    None => ui.label(blank()),
                };
                ui.end_row();
            }

            label(ui, "cut").help(&app::READ_CUT);
            match &f.cut {
                Some(text) => ui.label(value(text)),
                None => ui.label(blank()),
            };
            ui.end_row();

            label(ui, "removal").help(&app::READ_REMOVAL);
            match &f.removal {
                Some(text) => ui.label(value(text)),
                None => ui.label(blank()),
            };
            ui.end_row();

            label(ui, "time").help(&app::READ_TIME);
            ui.add(egui::Label::new(value(&f.time)).wrap());
            ui.end_row();

            label(ui, "tool at").help(&app::READ_POSITION);
            ui.label(value(&f.position));
            ui.end_row();

            label(ui, "found").help(&app::READ_FOUND);
            match found {
                0 => ui.label(blank()),
                1 => ui.label(value("1 thing, below")),
                n => ui.label(value(&format!("{n} things, below"))),
            };
            ui.end_row();
        });
}

/// Three small boxes, thin, in the window and thick, the one where most of
/// the move's time in material falls filled in its colour, the others faint;
/// hovered, each state's share of that time.
fn gauge(ui: &mut egui::Ui, state: Option<State>, shares: [f64; 3]) {
    let (each, gap, height) = (12.0, theme::SPACE_1, 8.0);
    let size = egui::vec2(3.0 * each + 2.0 * gap, height);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter();
    for (i, (s, shade)) in GAUGE.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let x = rect.left() + i as f32 * (each + gap);
        let r = egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(each, height));
        let color = ColorBy::Chip.shade_srgb(*shade);
        if Some(*s) == state {
            painter.rect_filled(r, theme::RADIUS_SM, theme::egui_color(color));
        } else {
            let faint = theme::mix(theme::surface_2(), color, 0.25);
            painter.rect_filled(r, theme::RADIUS_SM, theme::egui_color(faint));
        }
    }
    let pct = |v: f64| format!("{:.0}%", 100.0 * v);
    let [thin, inside, thick] = shares;
    response.on_hover_text(format!(
        "of its cutting time: {} thin, {} in range, {} thick",
        pct(thin),
        pct(inside),
        pct(thick)
    ));
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests;
