//! The view's Display panel ([decision 0093], stage 4): what is drawn in the
//! view and how, for what the view shows, and only that.
//!
//! A quiet *Display* button under the view's caption opens it, laid over the
//! view at that corner, taking no room from it; open or shut is kept per
//! computer. For a setup it has the part, the stock's outline, the work
//! zero, the fixtures, the toolpaths, what they are coloured by with its
//! legend and the kinds of move with their counts; simulated, also the
//! cutter, each operation's toolpaths and how the cut stock is coloured,
//! with its legend. For a layout shown alone, its stocks' outline and its
//! zero; for a model, its zero.
//!
//! Shut, while the toolpaths are coloured by a measure or the cut stock
//! compared with the part, the legend stays in its place under the button,
//! so the colours can still be read.
//!
//! [decision 0093]: ../../../docs/decisions/0093-what-is-shown.md

use eframe::egui;

use crate::document::{SetupState, SetupView, op_bit, playing_back};
use crate::playback::{look, thousands};
use camcraft_ui::field::choice;
use camcraft_ui::help::Help;
use camcraft_ui::help::topics::app;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, hint_text, section_label};
use camcraft_view::roles;
use camcraft_view::scene::Scene;
use camcraft_view::shading::ColorBy;
use camcraft_view::stock::stock_view::{CLASSES, Class, ColorMode, cell_color, class_name};
use camcraft_view::viewport::OutlineKind;

/// What the button says.
pub const DISPLAY: &str = "Display";

/// How wide the panel is, in points.
const WIDTH: f32 = 236.0;

/// What is left clear at the foot of the view, in points: the line saying
/// how the view is turned.
const FOOT: f32 = 30.0;

/// What the view shows, as the panel offers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// A setup, simulated or not, Simulate `on`.
    Setup { on: bool },
    /// A layout, alone.
    Layout,
    /// A model, alone.
    Model,
}

fn open_id() -> egui::Id {
    egui::Id::new("display-open")
}

/// Whether the panel is open: kept per computer.
pub fn is_open(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.get_persisted::<bool>(open_id()))
        .unwrap_or(false)
}

/// Open or shut the panel.
pub fn set_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_persisted(open_id(), open));
}

/// The button at `at`, in the view `view`, and under it the panel, open, or
/// shut, the legend where the view is coloured by something to be read, for
/// `state` showing `what`. Whether the pointer is over any of it, so a click
/// there picks nothing in the view.
pub fn show(
    ui: &egui::Ui,
    (view, at): (egui::Rect, egui::Pos2),
    state: &mut SetupState,
    what: What,
) -> bool {
    let ctx = ui.ctx().clone();
    let open = is_open(&ctx);
    let button = egui::Area::new(egui::Id::new("display-button"))
        .order(egui::Order::Middle)
        .fixed_pos(at)
        .constrain_to(view)
        .show(&ctx, |ui| {
            drawn_in(ui);
            widgets::lit_button(ui, open, DISPLAY, theme::TEXT_SM, Some(ground(open)))
                .help(&app::DISPLAY)
        })
        .inner;
    if button.clicked() {
        set_open(&ctx, !open);
    }
    let open = is_open(&ctx);
    let below = button.rect.left_bottom() + egui::vec2(0.0, theme::SPACE_2);
    let room = (view.bottom() - FOOT - below.y).max(80.0);
    let over = if open {
        Some(card(&ctx, ("display-panel", view, below), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("display")
                .max_height(room)
                .show(ui, |ui| contents(ui, state, what));
        }))
    } else {
        legend_shut(state, what).map(|shut| {
            card(&ctx, ("display-legend", view, below), |ui| {
                legend(ui, state, shut);
            })
        })
    };
    // Where it was drawn, for a picture to find what is in it.
    #[cfg(all(test, feature = "ui-snapshots"))]
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::new("display-rect"),
            over.map_or(button.rect, |r| r.union(button.rect)),
        );
    });
    let pointer = ctx.pointer_hover_pos();
    button.hovered() || button.clicked() || over.zip(pointer).is_some_and(|(r, p)| r.contains(p))
}

/// Where the button, the panel or the legend is drawn, for a picture to
/// tell what is in them from what is under them: nothing outside the
/// pictures.
#[cfg_attr(
    not(all(test, feature = "ui-snapshots")),
    allow(unused_variables, clippy::missing_const_for_fn)
)]
fn drawn_in(ui: &egui::Ui) {
    #[cfg(all(test, feature = "ui-snapshots"))]
    {
        let id = ui.unique_id();
        ui.data_mut(|d| {
            let uis = d.get_temp_mut_or_default::<Vec<egui::Id>>(egui::Id::new("display-uis"));
            if !uis.contains(&id) {
                uis.push(id);
            }
        });
    }
}

/// The ground the button and the panel are drawn on: the panel's, a little
/// see-through shut, so the view shows through it.
fn ground(open: bool) -> egui::Color32 {
    let surface = theme::egui_color(theme::surface_1());
    if open {
        surface
    } else {
        surface.gamma_multiply(0.85)
    }
}

fn edge() -> egui::Stroke {
    egui::Stroke::new(1.0, theme::egui_color(theme::border()))
}

/// A card laid over the view `view` at `at`, as wide as the panel, drawn by
/// `add`: where it is.
fn card(
    ctx: &egui::Context,
    (id, view, at): (&str, egui::Rect, egui::Pos2),
    add: impl FnOnce(&mut egui::Ui),
) -> egui::Rect {
    egui::Area::new(egui::Id::new(id))
        .order(egui::Order::Middle)
        .fixed_pos(at)
        // Within the view's height; across, where the least window leaves
        // the view narrower than the panel, over the panel beside it
        // rather than cut off.
        .constrain_to(view.with_max_x(ctx.content_rect().right()))
        .show(ctx, |ui| {
            drawn_in(ui);
            // An area is laid out in the size it had last: room to grow
            // into, as what it holds grows, down to the foot of the view.
            ui.set_max_height((view.bottom() - FOOT - at.y).max(80.0));
            egui::Frame::new()
                .fill(ground(true))
                .stroke(edge())
                .corner_radius(theme::RADIUS_SM)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(WIDTH);
                    add(ui);
                });
        })
        .response
        .rect
}

/// What is drawn of `state`, showing `what`, and how.
fn contents(ui: &mut egui::Ui, state: &mut SetupState, what: What) {
    match what {
        What::Layout => {
            let tabs = has_tabs(state);
            let view = &mut state.view;
            choice::toggle(ui, &mut view.view.stock, "stocks' outline").help(&app::SHOW_STOCKS);
            if tabs {
                choice::toggle(ui, &mut view.view.tabs, "tabs").help(&app::SHOW_TABS);
            }
            choice::toggle(ui, &mut view.view.origin, "zero").help(&app::SHOW_ZERO);
        }
        What::Model => {
            choice::toggle(ui, &mut state.view.view.origin, "zero").help(&app::SHOW_ZERO);
        }
        What::Setup { on } => setup(ui, state, on),
    }
}

/// Whether tabs are drawn for `state`: only then is there a box for them,
/// as a box that shows nothing says nothing.
fn has_tabs(state: &SetupState) -> bool {
    state
        .ready
        .as_ref()
        .is_some_and(|l| l.outline.iter().any(|o| o.kind == OutlineKind::Tab))
}

/// What is drawn of a setup, Simulate `on` or off, and how.
fn setup(ui: &mut egui::Ui, state: &mut SetupState, on: bool) {
    let back = playing_back(state, on);
    let look = look(state, on);
    let has_fixtures = state
        .ready
        .as_ref()
        .and_then(|l| l.prepared.as_ref().ok())
        .is_some_and(|p| !p.fixtures.is_empty());
    let tabs = has_tabs(state);
    let view = &mut state.view;
    choice::toggle(ui, &mut view.looks.of_mut(look).part, "part").help(&app::SHOW_PART);
    choice::toggle(ui, &mut view.view.stock, "stock outline").help(&app::SHOW_STOCK);
    if tabs {
        choice::toggle(ui, &mut view.view.tabs, "tabs").help(&app::SHOW_TABS);
    }
    choice::toggle(ui, &mut view.view.origin, "work zero").help(&app::SHOW_WORK_ZERO);
    // Only for a setup with some: a box that shows nothing says nothing.
    if has_fixtures {
        choice::toggle(ui, &mut view.view.fixtures, "fixtures").help(&app::SHOW_FIXTURES);
    }
    let Some(ran) = &state.ran else {
        return;
    };
    if back {
        choice::toggle(ui, &mut view.show_cutter, "cutter").help(&app::SHOW_CUTTER);
    }
    choice::toggle(ui, &mut view.looks.of_mut(look).toolpaths, "toolpaths")
        .help(&app::SHOW_TOOLPATHS);
    toolpaths(ui, view, &ran.scene, back);
    if back {
        ui.separator();
        material(ui, state);
    }
}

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

/// One row of a legend: `left`, then at the right its count, `count`.
fn legend_row(ui: &mut egui::Ui, count: usize, left: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        left(ui);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(hint_text(thousands(count)));
        });
    });
}

/// What the toolpaths are coloured by, with a legend of what each colour
/// means where it is a measure; then the toolpaths by kind, and simulated,
/// by operation, each with its count. As designed, the selection says which
/// operations'. An operation is gone to by selecting it in the tree.
fn toolpaths(ui: &mut egui::Ui, view: &mut SetupView, scene: &Scene, back: bool) {
    ui.add_space(theme::SPACE_2);
    // By the grain only where the stock gives one, or it is chosen already:
    // a setup kept coloured by it before it is run again is not changed.
    let mut offered = ColorBy::offered(scene);
    if !offered.contains(&view.view.color_by) {
        offered.push(view.view.color_by);
    }
    ui.horizontal(|ui| {
        ui.label("colour by");
        choice::select(ui, "color-by", &mut view.view.color_by, &offered, |c| {
            c.name()
        })
        .help(&app::COLOR_BY);
    });
    let by = view.view.color_by;
    shades(ui, by, scene);
    ui.add_space(theme::SPACE_2);
    for (i, role) in roles::ROLES.iter().enumerate() {
        let n = scene.role_counts.get(i).copied().unwrap_or(0);
        if n == 0 {
            continue;
        }
        legend_row(ui, n, |ui| {
            bit(ui, &mut view.view.roles, i, "");
            // Coloured by a measure, a kind's colour is not drawn.
            if by == ColorBy::Kind {
                swatch(ui, theme::egui_color(roles::role_srgb(*role)));
            }
            ui.label(roles::role_name(*role));
        });
    }
    if back && scene.ops.len() > 1 {
        ui.add_space(4.0);
        for (i, op) in scene.ops.iter().enumerate() {
            legend_row(ui, op.count, |ui| {
                let name = format!("{}. {}", i + 1, op.name);
                if op_bit(i) == 0 {
                    // Past those the view can leave out.
                    ui.label(name);
                    return;
                }
                let mut on = !view.hidden.contains(&op.name);
                if choice::toggle(ui, &mut on, name).changed() {
                    if on {
                        view.hidden.remove(&op.name);
                    } else {
                        view.hidden.insert(op.name.clone());
                    }
                }
            });
        }
    }
}

/// Where `by` is a measure, a legend of its classes with how many moves of
/// `scene` fall in each, and why where it cannot be worked out.
fn shades(ui: &mut egui::Ui, by: ColorBy, scene: &Scene) {
    if by == ColorBy::Kind {
        return;
    }
    let why = match by {
        ColorBy::Speed if scene.machine.is_none() => Some(
            "There is no machine, or its motion is not set, so the speed reached is not known.",
        ),
        ColorBy::Chip if scene.ops.iter().all(|o| !matches!(o.chips, Some(Ok(_)))) => Some(
            "No chips are worked out. An operation's tool needs its flutes set, and it needs a spindle speed.",
        ),
        ColorBy::Grain if !scene.grained => Some(
            "The stock has no grain on top in this setup. Its grain is not set, it is a metal, or the setup cuts its side.",
        ),
        ColorBy::Grain => Some(
            "Only finishing operations are read, because a roughing's walls are cut again. Against the grain, conventional is drawn wide.",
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
        legend_row(ui, n, |ui| {
            // A class drawn wide has a wide swatch.
            let wide = if by.wide(shade) { 16.0 } else { 10.0 };
            let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 10.0), egui::Sense::hover());
            let r = egui::Rect::from_min_size(r.min, egui::vec2(wide, 10.0));
            ui.painter()
                .rect_filled(r, 2.0, theme::egui_color(by.shade_srgb(shade)));
            ui.label(name);
        });
    }
}

/// How the cut stock is coloured, and a legend of its cells.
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
    cells(ui, state);
}

/// A legend of the cut stock's cells as it is coloured, with how many of
/// each, and what its drawing leaves out.
fn cells(ui: &mut egui::Ui, state: &SetupState) {
    let mode = state.view.transport.color;
    // As the thread last counted them, without locking the image it writes.
    let Some(live) = state.drawn_stock() else {
        return;
    };
    let classes: &[Class] = match mode {
        ColorMode::Compare => &CLASSES,
        ColorMode::Material => &[Class::Gouge],
    };
    for &class in classes {
        legend_row(ui, live.count(class), |ui| {
            swatch(ui, theme::egui_color(cell_color(mode, class, 0.0)));
            ui.label(class_name(class));
        });
    }
    if let Some(note) = filled_note(live.voids_filled()) {
        widgets::hint(ui, &note);
    }
}

/// What the view is coloured by that must be read while the panel is shut:
/// the toolpaths by a measure, the cut stock compared with the part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shut {
    paths: Option<ColorBy>,
    compare: bool,
}

/// What of `state`, showing `what`, needs its legend with the panel shut:
/// `None` where nothing does.
fn legend_shut(state: &SetupState, what: What) -> Option<Shut> {
    let What::Setup { on } = what else {
        return None;
    };
    state.ran.as_ref()?;
    let view = &state.view;
    let by = view.view.color_by;
    let paths = (by != ColorBy::Kind && view.looks.of(look(state, on)).toolpaths).then_some(by);
    let compare = playing_back(state, on) && view.transport.color == ColorMode::Compare;
    (paths.is_some() || compare).then_some(Shut { paths, compare })
}

/// The legend shown with the panel shut: what is coloured by what.
fn legend(ui: &mut egui::Ui, state: &SetupState, shut: Shut) {
    let Some(ran) = &state.ran else {
        return;
    };
    if let Some(by) = shut.paths {
        ui.label(hint_text(format!("toolpaths by {}", by.name())));
        shades(ui, by, &ran.scene);
    }
    if shut.compare {
        if shut.paths.is_some() {
            ui.add_space(theme::SPACE_2);
        }
        ui.label(hint_text("cut stock, compared with the part"));
        cells(ui, state);
    }
}

/// What the cut stock's drawing leaves out, where it leaves anything out:
/// the columns with more hollows one above another than it draws (decision
/// 0079), `filled` of them.
fn filled_note(filled: u64) -> Option<String> {
    (filled > 0).then(|| {
        format!(
            "{} {} of the stock {} more than two hollows one above another. \
             The ones above the lowest two are drawn filled in. The simulation \
             keeps them all.",
            camcraft_session::checks::thousands(filled),
            if filled == 1 { "column" } else { "columns" },
            if filled == 1 { "has" } else { "have" },
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{What, legend_shut};
    use crate::document::SetupState;
    use camcraft_view::shading::ColorBy;

    /// The drawing says so where it fills in hollows, and says nothing where
    /// it does not.
    #[test]
    fn columns_drawn_filled_are_noted_in_words() {
        assert_eq!(super::filled_note(0), None);
        assert_eq!(
            super::filled_note(1).as_deref(),
            Some(
                "1 column of the stock has more than two hollows one above another. \
                 The ones above the lowest two are drawn filled in. The simulation keeps them all."
            )
        );
        assert!(
            super::filled_note(12_345)
                .is_some_and(|n| n.starts_with("12,345 columns of the stock have more"))
        );
    }

    /// Shut, a legend stays only where there is something to read by it: a
    /// setup's run, not one not run; never a layout or a model. (A run's,
    /// coloured by a measure or compared, is held in the pictures.)
    #[test]
    fn the_legend_stays_only_where_colours_need_reading() {
        let mut state = SetupState::new(&Default::default());
        let setup = What::Setup { on: false };
        state.view.view.color_by = ColorBy::Chip;
        assert_eq!(legend_shut(&state, setup), None, "nothing run");
        assert_eq!(legend_shut(&state, What::Layout), None);
        assert_eq!(legend_shut(&state, What::Model), None);
    }
}
