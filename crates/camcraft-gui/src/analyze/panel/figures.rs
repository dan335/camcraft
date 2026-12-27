//! The figures block: what the operations read come to, and whether their
//! paths make sense, a label and its lines each.

use eframe::egui;

use camcraft_toolpath::path::grain::Eased;
use camcraft_toolpath::path::grain::ways::Ways;
use camcraft_toolpath::path::walls::WallCount;

use crate::analyze::summary::Summary;
use crate::playback::thousands;
use camcraft_view::scene::{Scene, clock};
use camcraft_ui::help::topics::app;
use camcraft_ui::help::{Help, Topic};
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets;

/// A share as a whole percentage.
fn pct(part: f64, whole: f64) -> String {
    if whole > 0.0 {
        format!("{:.0}%", 100.0 * part / whole)
    } else {
        "0%".into()
    }
}

/// A distance, long ones in metres or feet.
fn distance(m: Measure, mm: f64) -> String {
    match m {
        Measure::Metric if mm >= 1000.0 => format!("{:.2} m", mm / 1000.0),
        Measure::Imperial if mm >= 12.0 * 25.4 => format!("{:.1} ft", mm / (12.0 * 25.4)),
        _ => m.length(mm, 1),
    }
}

/// What *Use grain direction* did to an operation's feeds, `e`, as the
/// grain row says it: how much of the against is cut slower, its mean feed
/// as asked, by the share alone and as cut, and how much the floor held
/// faster, or that there was none to hold it.
fn eased_words(m: Measure, e: &Eased) -> String {
    let feed = |mm: f64| format!("{} {}", m.number(mm, 0), m.feed_unit());
    let floor = if !e.floor {
        "; no floor: the tool's flutes or the speed not set".to_string()
    } else if e.held > 0.0 {
        format!(
            "; the floor held {} faster, the chip no thinner than an edge cuts",
            distance(m, e.held)
        )
    } else {
        String::new()
    };
    format!(
        "; eased {} of {} against, at {} set, {} by the share, {} cut{floor}",
        distance(m, e.eased),
        distance(m, e.against),
        feed(e.mean.asked),
        feed(e.mean.share),
        feed(e.mean.eased),
    )
}

/// What *Use grain direction* did to a finish that cuts both ways, `w`, as
/// the grain row says it: what it turned to climb, and how much of what it
/// cut conventional against the grain is still so.
fn ways_words(m: Measure, w: &Ways) -> String {
    format!(
        "; turned {} rings and {} passes, {} cut backwards in {} stretches, {} of {} conventional left",
        thousands_u64(u64::from(w.rings)),
        thousands_u64(u64::from(w.passes)),
        distance(m, w.length),
        thousands_u64(u64::from(w.stretches)),
        distance(m, w.left),
        distance(m, w.conventional),
    )
}

/// What *Use grain direction* did to an operation's closed passes round
/// walls, `w`, as the grain row says it: how many were started on long
/// grain, how many of their outside corners are weak, and how many end
/// corners were cut first, and how many had no room to be.
fn walls_words(w: &WallCount) -> String {
    let room = if w.no_room > 0 {
        format!(
            ", {} with no room past the corner",
            thousands_u64(w.no_room)
        )
    } else {
        String::new()
    };
    format!(
        "; {} closed {} started where most along the grain, {} of {} outside corners weak, {} of them cut first{room}",
        thousands_u64(w.passes),
        if w.passes == 1 { "pass" } else { "passes" },
        thousands_u64(w.weak),
        thousands_u64(w.corners),
        thousands_u64(w.first)
    )
}

/// A count with its thousands apart, as [`thousands`] writes one.
fn thousands_u64(n: u64) -> String {
    thousands(usize::try_from(n).unwrap_or(usize::MAX))
}

/// The figures, as text: each a label and its lines, never blank.
pub(in crate::analyze) fn figure_rows(
    s: &Summary,
    scene: &Scene,
    m: Measure,
) -> Vec<(&'static str, Vec<String>, &'static Topic)> {
    let name = |op: usize| {
        scene
            .ops
            .get(op)
            .map_or(String::new(), |o| format!("{}. {}", op + 1, o.name))
    };
    let mut rows = Vec::new();
    let time = match (&scene.machine, s.asked) {
        (Some(machine), Some(asked)) => vec![
            format!("{} on machine '{machine}'", clock(s.time)),
            format!("{} at the set feeds", clock(asked)),
        ],
        _ => vec![format!("{} at the set feeds, estimated", clock(s.time))],
    };
    rows.push(("time", time, &app::AN_TIME));
    rows.push(("fed", vec![distance(m, s.fed)], &app::AN_FED));
    let material = match (s.material, s.air()) {
        (Some(inside), Some(air)) => vec![
            format!("{} cutting, {}", clock(inside), pct(inside, s.time)),
            format!("{} in air, {}", clock(air), pct(air, s.time)),
        ],
        _ => vec!["not read on this run".into()],
    };
    rows.push(("cutting", material, &app::AN_MATERIAL));
    let mut chips = Vec::new();
    if let Some(c) = &s.chips {
        let all = c.seconds.total();
        // Of which operations, where some read have none.
        let of = if s.no_chips.is_empty() {
            String::new()
        } else {
            let names: Vec<String> = c.ops.iter().map(|&op| name(op)).collect();
            format!("of {}: ", names.join(", "))
        };
        chips.push(format!(
            "{of}{} thin, {} in the window, {} thick",
            pct(c.seconds.below, all),
            pct(c.seconds.inside, all),
            pct(c.seconds.above, all)
        ));
        if let Some((v, op)) = c.largest {
            chips.push(format!("largest {}, in {}", m.length(v, 3), name(op)));
        }
    }
    for (op, why) in &s.no_chips {
        chips.push(format!("{}: none, {why}", name(*op)));
    }
    rows.push(("chips", chips, &app::AN_CHIPS));
    // In a metal only, so a job in wood reads as it always has.
    if s.metal {
        let mut power = Vec::new();
        if let Some(p) = &s.power {
            if let Some((kw, nm, share, op)) = p.most {
                let share = share.map_or(String::new(), |v| {
                    format!(", {:.0}% of the spindle", 100.0 * v)
                });
                power.push(format!(
                    "most {kw:.2} kW, {nm:.2} N·m{share}, in {}",
                    name(op)
                ));
            }
            if let Some(kw) = p.typical {
                power.push(format!("typical {kw:.2} kW"));
            }
            if p.over_spindle > 0.0 {
                power.push(format!(
                    "more torque than the spindle has for {}",
                    clock(p.over_spindle)
                ));
            }
            if let Some((mm, limit, op)) = p.most_bend {
                let over = if p.over_bend > 0.0 {
                    format!(
                        ", past the {} limit for {}",
                        m.length(limit, 3),
                        clock(p.over_bend)
                    )
                } else {
                    String::new()
                };
                power.push(format!(
                    "bends its tool up to {} at the tip, in {}{over}",
                    m.length(mm, 3),
                    name(op)
                ));
            }
        }
        for (op, why) in &s.no_power {
            power.push(format!("{}: none, {why}", name(*op)));
        }
        if power.is_empty() {
            power.push("none worked out".into());
        }
        rows.push(("power", power, &app::AN_POWER));
    }
    let deepest = match s.deepest {
        None => vec!["not read on this run".into()],
        Some(d) if s.full_width > 0.0 => vec![
            m.length(d, 1),
            format!(
                "full width for {}, at most {} deep",
                distance(m, s.full_width),
                m.length(s.full_width_deepest, 1)
            ),
        ],
        Some(d) => vec![m.length(d, 1), "never full width".into()],
    };
    rows.push(("deepest", deepest, &app::AN_DEEPEST));
    let e = s.entries;
    // How it goes down, only where it goes down into material at all.
    let mut entries = Vec::new();
    if e.helix + e.ramp + e.straight > 0 {
        entries.push(format!(
            "{} down a helix, {} down a ramp, {} straight down",
            thousands(e.helix),
            thousands(e.ramp),
            thousands(e.straight)
        ));
    }
    entries.push(format!("{} lifts", thousands(s.lifts)));
    rows.push(("entries", entries, &app::AN_ENTRIES));
    rows.push(("removed", vec![m.volume(s.removed)], &app::AN_REMOVED));
    // Where the stock gives a grain only, so a job without one reads as it
    // always has.
    if s.grained {
        let mut grain: Vec<String> = s
            .grain
            .iter()
            .map(|(op, g, eased, walls, ways)| {
                format!(
                    "{}: {} against, {} of it conventional, {} climbing; {} with, of {} cutting{}{}{}",
                    name(*op),
                    distance(m, g.against),
                    distance(m, g.conventional),
                    distance(m, g.climbing),
                    distance(m, g.with),
                    distance(m, g.in_material),
                    ways.map_or(String::new(), |w| ways_words(m, &w)),
                    eased.map_or(String::new(), |e| eased_words(m, &e)),
                    walls.map_or(String::new(), |w| walls_words(&w))
                )
            })
            .collect();
        if grain.is_empty() {
            grain.push("no finishing operation read".into());
        }
        rows.push(("grain", grain, &app::AN_GRAIN));
    }
    rows
}

/// Whether the paths read make sense, as text: each a label and its lines,
/// never blank ([`camcraft_toolpath::load::sense`]).
pub(in crate::analyze) fn sense_rows(
    s: &Summary,
    scene: &Scene,
    m: Measure,
) -> Vec<(&'static str, Vec<String>, &'static Topic)> {
    use camcraft_toolpath::load::sense::KINDS;
    let name = |op: usize| {
        scene
            .ops
            .get(op)
            .map_or(String::new(), |o| format!("{}. {}", op + 1, o.name))
    };
    let n = &s.sense;
    if n.read == 0 {
        return vec![("read", vec!["not read on this run".into()], &app::SENSE)];
    }
    // Each row only where its measure applies to something read: entries
    // where one went down into material, lifts that could have stayed down
    // where it lifted, which side where it was asked to cut one way, a
    // finish's depth where it finishes a surface, the entry feeds where it is
    // fed at them.
    let mut rows = Vec::new();
    if n.entries > 0 {
        let mut entries = vec![format!(
            "{} helix or ramp entries into the stock; {} took less than the tool's own body",
            thousands(n.entries),
            thousands(n.starved)
        )];
        if let Some((took, own, op)) = n.least {
            entries.push(format!(
                "the least {} of the {} its body would, in {}",
                m.volume(took),
                m.volume(own),
                name(op)
            ));
        }
        rows.push(("entries", entries, &app::SN_ENTRIES));
    }
    let air: Vec<String> = KINDS
        .iter()
        .zip(n.air)
        .filter(|(_, (t, _))| *t > 0.0)
        .map(|(k, (t, d))| format!("{} {}, {}", k.name(), clock(t), distance(m, d)))
        .collect();
    rows.push((
        "fed in air",
        if air.is_empty() {
            vec!["none".into()]
        } else {
            air
        },
        &app::SN_AIR,
    ));
    if let Some((h, op)) = n.highest.filter(|_| n.entries > 0) {
        rows.push((
            "above",
            vec![format!(
                "{} fed down before meeting the stock; the highest {} up, in {}",
                clock(n.above_seconds),
                m.length(h, 2),
                name(op)
            )],
            &app::SN_ABOVE,
        ));
    }
    let lifts = vec![if n.lifts > 0 {
        format!(
            "{} lifts; {} could have stayed down, {}",
            thousands(n.lifts),
            thousands(n.needless),
            clock(n.needless_seconds)
        )
    } else {
        "never lifts".into()
    }];
    rows.push(("lifts", lifts, &app::SN_LIFTS));
    let [right, left, both] = n.sides;
    let sided = right + left + both;
    if n.directed > 0 {
        let mut sides = vec![format!(
            "{} climb, {} conventional, {} both sides",
            pct(right, sided),
            pct(left, sided),
            pct(both, sided)
        )];
        if n.against > 0 {
            sides.push(format!(
                "{} of {} passes mostly the other way from the one set",
                thousands(n.against),
                thousands(n.held)
            ));
        }
        rows.push(("side", sides, &app::SN_SIDES));
    }
    let turns: usize = n.turns.iter().sum();
    let by: Vec<String> = KINDS
        .iter()
        .zip(n.turns)
        .filter(|(_, c)| *c > 0)
        .map(|(k, c)| format!("{} into a {}", thousands(c), k.name()))
        .collect();
    let mut turning = vec![if by.is_empty() {
        "never turns back while cutting".into()
    } else {
        format!(
            "turns back while cutting {}: {}",
            thousands(turns),
            by.join(", ")
        )
    }];
    if let Some(t) = n.slowing {
        turning.push(format!("slowing while cutting takes {}", clock(t)));
    }
    rows.push(("turning", turning, &app::SN_TURNS));
    let (half, bit) = (n.deeper_than_half, n.deeper_than_bit);
    if n.finishing > 0 {
        rows.push((
            "finish",
            vec![if half.length > 0.0 {
                format!(
                    "deeper than half its bit {}, {}; than all of it {}, {}",
                    distance(m, half.length),
                    clock(half.seconds),
                    distance(m, bit.length),
                    clock(bit.seconds)
                )
            } else {
                "no finishing cut deeper than half its bit".into()
            }],
            &app::SN_FINISH,
        ));
    }
    if n.entry_moves > 0 {
        rows.push((
            "entry feeds",
            vec![format!(
                "{} of the cutting time at the ramp or plunge feed",
                pct(n.entry_feed, n.in_material)
            )],
            &app::SN_ENTRY_FEED,
        ));
    }
    rows
}

/// A figure as the tab writes it: a label, its lines, and its help.
type Row = (&'static str, Vec<String>, &'static Topic);

/// A block of rows, each a label and its lines.
fn rows_block(ui: &mut egui::Ui, id: &str, rows: &[Row]) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing(egui::vec2(theme::SPACE_4, theme::ROW_GAP))
        .min_col_width(68.0)
        .show(ui, |ui| {
            for (label, lines, topic) in rows {
                ui.label(
                    egui::RichText::new(*label)
                        .size(theme::TEXT_XS)
                        .color(theme::egui_color(theme::text_3())),
                )
                .help(topic);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = theme::SPACE_1;
                    for line in lines {
                        ui.add(
                            egui::Label::new(
                                widgets::mono(line.as_str(), theme::TEXT_SM)
                                    .color(theme::egui_color(theme::text_1())),
                            )
                            .wrap(),
                        );
                    }
                });
                ui.end_row();
            }
        });
}

/// The figures block.
pub(super) fn figures(ui: &mut egui::Ui, figures: &[Row], sense: &[Row]) {
    rows_block(ui, "analyze-figures", figures);
    ui.add_space(theme::SPACE_4);
    ui.horizontal(|ui| {
        ui.label(widgets::section_label("Does the path make sense"))
            .help(&app::SENSE);
    });
    ui.add_space(theme::SPACE_2);
    rows_block(ui, "analyze-sense", sense);
}
