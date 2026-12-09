//! The setup's panel on the left: what its last run did, what is shown of it, and
//! the steep descents; with the material shown, also how it is coloured.

use eframe::egui;
use glam::DVec3;

use super::{go_to, jump_to, paths_fit, playing_back, showing_material, thousands};
use crate::document::{RanSetup, SetupState, SetupView};
use crate::help::Help;
use crate::help::topics::app;
use crate::stock::stock_view::{CLASSES, Class, ColorMode, cell_color, class_name};
use crate::ui::field::choice;
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::widgets::{self, hint_text, section_label};
use crate::view::scene::{Scene, Steep};
use crate::view::shading::ColorBy;

/// A checkbox for one bit of a mask.
fn bit(ui: &mut egui::Ui, mask: &mut u32, index: usize, label: impl Into<egui::WidgetText>) {
    let Some(flag) = u32::try_from(index).ok().and_then(|i| 1u32.checked_shl(i)) else {
        return;
    };
    let mut on = *mask & flag != 0;
    if choice::toggle(ui, &mut on, label).changed() {
        if on {
            *mask |= flag;
        } else {
            *mask &= !flag;
        }
    }
}

/// A square of `color`, as a legend keys what it names.
fn swatch(ui: &mut egui::Ui, color: egui::Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 2.0, color);
}

/// One row of a legend: `left`, then at the right its count, `count`, and
/// before that `right`.
fn legend_row(
    ui: &mut egui::Ui,
    count: usize,
    left: impl FnOnce(&mut egui::Ui),
    right: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        left(ui);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            right(ui);
            ui.label(hint_text(thousands(count)));
        });
    });
}

/// What the last run found, in a line or two: verified, or what is wrong.
/// Each operation's time is in the tree, and every check in its window.
pub fn result(ui: &mut egui::Ui, state: &SetupState, m: Measure) {
    let Some(ran) = &state.ran else {
        return;
    };
    let result = &ran.ran.result;
    let v = &result.verify;
    if result.is_clean() {
        ui.colored_label(widgets::Level::Ok.color(), "Verified: no gouges.");
    } else {
        ui.colored_label(
            widgets::Level::Err.color(),
            format!(
                "NOT verified: {} gouged column(s), deepest {}.",
                camcraft_session::checks::thousands(v.gouged),
                m.length(v.deepest_gouge_mm, 3)
            ),
        );
    }
    for op in result
        .operations
        .iter()
        .filter(|o| o.sim.rapid_contacts > 0)
    {
        ui.colored_label(
            widgets::Level::Err.color(),
            format!(
                "{}: {} rapid move(s) through the stock.",
                op.name, op.sim.rapid_contacts
            ),
        );
    }
}

/// What to show, and the material when it is. Returns a point to bring the
/// camera in on, when a steep descent is clicked.
pub fn controls(ui: &mut egui::Ui, state: &mut SetupState, m: Measure) -> Option<(DVec3, f32)> {
    let back = playing_back(state);
    let material = showing_material(state);
    let fits = paths_fit(state);
    let view = &mut state.view;
    ui.label(section_label("Show"));
    if !back {
        // Setting up, the part with what places it, or the material in its
        // place; the material once there is a run to show it from.
        ui.add_enabled_ui(fits, |ui| {
            choice::segmented(
                ui,
                &mut view.material,
                &[(false, "part"), (true, "cut stock")],
            )
            .help(&app::SHOW_MATERIAL);
        });
        if view.material && !fits {
            ui.label(hint_text("Generate to see the cut stock."));
        }
    }
    let look = super::look(state);
    let has_fixtures = state
        .layout
        .as_ref()
        .and_then(|l| l.prepared.as_ref().ok())
        .is_some_and(|p| !p.fixtures.is_empty());
    let view = &mut state.view;
    if back || !material {
        choice::toggle(ui, &mut view.looks.of_mut(look).part, "part").help(&app::SHOW_PART);
        choice::toggle(ui, &mut view.view.stock, "stock outline").help(&app::SHOW_STOCK);
        choice::toggle(ui, &mut view.view.origin, "work zero").help(&app::SHOW_WORK_ZERO);
    }
    // Only for a setup with some: a box that shows nothing says nothing.
    if has_fixtures {
        choice::toggle(ui, &mut view.view.fixtures, "fixtures").help(&app::SHOW_FIXTURES);
    }
    let Some(ran) = &state.ran else {
        return None;
    };
    if back {
        choice::toggle(ui, &mut view.show_cutter, "cutter").help(&app::SHOW_CUTTER);
    }
    choice::toggle(ui, &mut view.looks.of_mut(look).toolpaths, "toolpaths")
        .help(&app::SHOW_TOOLPATHS);
    // Stopping there, as every other jump does, rather than playing on.
    if let Some(end) = toolpaths(ui, view, &ran.scene, back) {
        go_to(state, end);
    }
    let marked = super::pins(state).len();
    if marked > 0 {
        ui.add_space(theme::SPACE_2);
        ui.add(
            egui::Label::new(hint_text(format!(
                "{} on the path: what the checks found at a move. Click one to go there.",
                marks_on_path(marked)
            )))
            .wrap(),
        )
        .help(&app::FINDINGS_ON_PATH);
    }
    if material {
        ui.separator();
        self::material(ui, state);
    }
    let ran = state.ran.as_ref()?;
    let go = steep(ui, ran, m);
    go.and_then(|s| jump_to(state, s))
}

/// What the toolpaths are coloured by, with a legend of what each colour
/// means where it is a measure; then the toolpaths by role, and playing back,
/// by operation, each with its count. Setting up, the selection says which
/// operations'. Where to go, when an operation's "go to end" is clicked: the
/// moves shown then.
fn toolpaths(ui: &mut egui::Ui, view: &mut SetupView, scene: &Scene, back: bool) -> Option<usize> {
    ui.add_space(theme::SPACE_2);
    let by = color_by(ui, view, scene);
    ui.add_space(theme::SPACE_2);
    for (i, role) in theme::ROLES.iter().enumerate() {
        let n = scene.role_counts.get(i).copied().unwrap_or(0);
        if n == 0 {
            continue;
        }
        legend_row(
            ui,
            n,
            |ui| {
                bit(ui, &mut view.view.roles, i, "");
                // Coloured by a measure, a role's colour is not drawn.
                if by == ColorBy::Kind {
                    swatch(ui, theme::egui_color(theme::role_srgb(*role)));
                }
                ui.label(theme::role_name(*role));
            },
            |_| {},
        );
    }
    let mut jump = None;
    if back && scene.ops.len() > 1 {
        ui.add_space(4.0);
        for (i, op) in scene.ops.iter().enumerate() {
            legend_row(
                ui,
                op.count,
                |ui| bit(ui, &mut view.view.ops, i, format!("{}. {}", i + 1, op.name)),
                |ui| {
                    let go = widgets::button(
                        ui,
                        widgets::Variant::Ghost,
                        widgets::Size::Sm,
                        None,
                        "go to end",
                    );
                    if go
                        .on_hover_text("show everything up to the end of this operation")
                        .clicked()
                    {
                        jump = Some(op.first + op.count);
                    }
                },
            );
        }
    }
    jump
}

/// `n` marks, as the panel counts them: `1 mark`, `3 marks`.
fn marks_on_path(n: usize) -> String {
    match n {
        1 => "1 mark".into(),
        n => format!("{} marks", thousands(n)),
    }
}

/// The picker of what the toolpaths are coloured by, and where it is a
/// measure, a legend of its classes with how many moves fall in each, and
/// why where it cannot be worked out. What it is now.
fn color_by(ui: &mut egui::Ui, view: &mut SetupView, scene: &Scene) -> ColorBy {
    ui.horizontal(|ui| {
        ui.label("colour by");
        choice::select(
            ui,
            "color-by",
            &mut view.view.color_by,
            &ColorBy::ALL,
            |c| c.name(),
        )
        .help(&app::COLOR_BY);
    });
    let by = view.view.color_by;
    if by == ColorBy::Kind {
        return by;
    }
    let why = match by {
        ColorBy::Speed if scene.machine.is_none() => Some(
            "No machine, or the NC program's machine does not say how it moves, so no speed reached is known.",
        ),
        ColorBy::Chip if scene.ops.iter().all(|o| !matches!(o.chips, Some(Ok(_)))) => Some(
            "No operation's chips are worked out: its tool must say its flutes, and it needs a spindle speed.",
        ),
        _ => None,
    };
    if let Some(why) = why {
        widgets::hint(ui, why);
    }
    let counts = by.counts(scene);
    for (shade, n) in (0u8..).zip(counts) {
        let Some(name) = by.shade_name(shade).filter(|_| n > 0) else {
            continue;
        };
        legend_row(
            ui,
            n,
            |ui| {
                // A class drawn wide has a wide swatch.
                let wide = if by.wide(shade) { 16.0 } else { 10.0 };
                let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 10.0), egui::Sense::hover());
                let r = egui::Rect::from_min_size(r.min, egui::vec2(wide, 10.0));
                ui.painter()
                    .rect_filled(r, 2.0, theme::egui_color(by.shade_srgb(shade)));
                ui.label(name);
            },
            |_| {},
        );
    }
    by
}

/// How the material is coloured, and a legend of its cells.
fn material(ui: &mut egui::Ui, state: &mut SetupState) {
    let view = &mut state.view;
    ui.label(section_label("Cut stock"));
    ui.horizontal(|ui| {
        ui.label("colours");
        choice::segmented_said(
            ui,
            &mut view.transport.color,
            &[
                (ColorMode::Material, "stock"),
                (ColorMode::Compare, "compare"),
            ],
            |c| match c {
                ColorMode::Material => "red where it cuts into the part".into(),
                _ => "coloured by how far it is from the part".into(),
            },
        );
    });
    let mode = view.transport.color;
    // As the thread last counted them, without locking the image it writes.
    let Some(live) = state.drawn_stock() else {
        return;
    };
    let classes: &[Class] = match mode {
        ColorMode::Compare => &CLASSES,
        ColorMode::Material => &[Class::Gouge],
    };
    for &class in classes {
        legend_row(
            ui,
            live.count(class),
            |ui| {
                swatch(ui, theme::egui_color(cell_color(mode, class, 0.0)));
                ui.label(class_name(class));
            },
            |_| {},
        );
    }
    if let Some(note) = filled_note(live.voids_filled()) {
        widgets::hint(ui, &note);
    }
}

/// What the material's drawing leaves out, where it leaves anything out: the
/// columns with more hollows one above another than it draws (decision 0079),
/// `filled` of them.
fn filled_note(filled: u64) -> Option<String> {
    (filled > 0).then(|| {
        format!(
            "{} {} of the stock {} more than two hollows one above another: \
             those above the lowest two are drawn filled in. The simulation \
             keeps them all.",
            camcraft_session::checks::thousands(filled),
            if filled == 1 { "column" } else { "columns" },
            if filled == 1 { "has" } else { "have" },
        )
    })
}

/// The steep descents, by operation and then deepest first. The one clicked.
fn steep(ui: &mut egui::Ui, ran: &RanSetup, m: Measure) -> Option<Steep> {
    let scene = &ran.scene;
    let mut go = None;
    if !scene.steep.is_empty() {
        ui.separator();
        ui.label(section_label("Steep descents"));
        ui.label(hint_text(
            "cutting descents that drop further than allowed while barely advancing",
        ));
        for (i, op) in scene.ops.iter().enumerate() {
            let mine: Vec<&Steep> = scene.steep.iter().filter(|s| s.op == i).collect();
            if mine.is_empty() {
                continue;
            }
            let deepest = mine.iter().map(|s| s.drop).fold(0.0, f64::max);
            // What the run allowed it.
            let allowance = ran
                .ran
                .result
                .operations
                .get(i)
                .map_or(0.0, |o| o.max_cut_step);
            ui.label(format!(
                "{}. {}: {} descent(s), deepest {} of {} allowed",
                i + 1,
                op.name,
                mine.len(),
                m.length(deepest, 2),
                m.length(allowance, 2)
            ));
        }
        // Deepest first, as the scene keeps them: the worst is the one to look at.
        ui.label(hint_text(format!(
            "drop, operation and position ({})",
            m.unit()
        )));
        egui::ScrollArea::vertical()
            .id_salt("steep")
            .max_height(160.0)
            .show(ui, |ui| {
                for s in scene.steep.iter().take(200) {
                    let label = format!(
                        "{}  {}. at {}, {}, {}",
                        m.number(s.drop, 2),
                        s.op + 1,
                        m.number(s.at.x, 1),
                        m.number(s.at.y, 1),
                        m.number(s.at.z, 1)
                    );
                    if ui
                        .selectable_label(false, egui::RichText::new(label).monospace())
                        .on_hover_text("go there, and show the stock as it stands there")
                        .clicked()
                    {
                        go = Some(*s);
                    }
                }
            });
    }
    go
}

#[cfg(test)]
mod tests {
    use crate::document::{SetupState, ViewMode};
    use crate::view::scene::Playhead;

    #[test]
    fn marks_are_counted_in_words() {
        assert_eq!(super::marks_on_path(1), "1 mark");
        assert_eq!(super::marks_on_path(3), "3 marks");
        assert_eq!(super::marks_on_path(1200), "1,200 marks");
    }

    /// The drawing says so where it fills in hollows, and says nothing where
    /// it does not.
    #[test]
    fn columns_drawn_filled_are_noted_in_words() {
        assert_eq!(super::filled_note(0), None);
        assert_eq!(
            super::filled_note(1).as_deref(),
            Some(
                "1 column of the stock has more than two hollows one above another: \
                 those above the lowest two are drawn filled in. The simulation keeps them all."
            )
        );
        assert!(
            super::filled_note(12_345)
                .is_some_and(|n| n.starts_with("12,345 columns of the stock have more"))
        );
    }

    /// Going to an operation's end stops there, as the other jumps do, rather
    /// than playing on into the next.
    #[test]
    fn going_to_an_operations_end_stops_there() {
        let mut state = SetupState::default();
        state.view.mode = ViewMode::Playback;
        state.view.transport.playing = true;
        super::go_to(&mut state, 12);
        assert!(!state.view.transport.playing);
        assert_eq!(state.view.at, Playhead::at(12));
        assert_eq!(state.view.mode, ViewMode::Playback);
    }
}
