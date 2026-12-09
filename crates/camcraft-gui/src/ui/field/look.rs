//! How a field looks in each of its states, from the palette's tokens alone,
//! so a theme file needs nothing new for it: the design system's `Input.jsx`
//! and its `--focus-ring`.
//!
//! | State | Frame | Inside |
//! |---|---|---|
//! | at rest | `border_strong` on `surface_1` | value `text_1`, unit `text_3` |
//! | under the pointer | the hover overlay on the fill | |
//! | keyboard in it | `accent`, and the focus ring | selection tint behind selected text |
//! | refused, or out of range | `err`, two wide, and a notch in its corner | |
//! | has a formula | as at rest | an ƒ at the left |
//! | disabled | faded with the rest of a disabled `Ui` | |

use eframe::egui;

use crate::ui::theme::{self, Palette};

/// What a field is doing, for how it is drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct State {
    /// The pointer is over it.
    pub hovered: bool,
    /// The keyboard is in it.
    pub focused: bool,
    /// What it holds or what was typed is wrong: refused, or out of range.
    pub wrong: bool,
}

/// The frame's fill and its edge, in `p`, for `state`.
pub fn frame(p: &Palette, state: State) -> (egui::Color32, egui::Stroke) {
    let fill = if state.hovered && !state.focused {
        p.hover_overlay().over(p.surface_1)
    } else {
        p.surface_1
    };
    let stroke = if state.wrong {
        egui::Stroke::new(2.0, theme::egui_color(error(p)))
    } else if state.focused {
        egui::Stroke::new(1.0, theme::egui_color(ring(p)))
    } else {
        egui::Stroke::new(1.0, theme::egui_color(rest(p)))
    };
    (theme::egui_color(fill), stroke)
}

/// The least contrast the focus ring and the error frame have with what is
/// behind them, the page and the field: the web's least for a part of a
/// control that must be seen (WCAG 2.2, 1.4.11).
const SEEN: f64 = 3.0;

/// The least contrast a resting field's frame has with what is behind it:
/// enough to find the field, which its value and its place in a row tell
/// too.
const FOUND: f64 = 1.5;

/// The colour of the focus ring and of the frame the keyboard is in:
/// `--border-focus`, the accent, drawn towards the text where a theme's
/// accent is too pale on its own page to be [`SEEN`].
pub fn ring(p: &Palette) -> [u8; 3] {
    standing_out(p.accent, p, SEEN)
}

/// The colour of a wrong field's frame and notch: `--err`, drawn towards the
/// text where it is too pale on its page to be [`SEEN`].
pub fn error(p: &Palette) -> [u8; 3] {
    standing_out(p.err, p, SEEN)
}

/// The colour of a resting field's frame: `--border-strong`, drawn towards
/// the text where it is too faint on its page to be [`FOUND`].
pub fn rest(p: &Palette) -> [u8; 3] {
    standing_out(p.border_strong, p, FOUND)
}

/// `c`, or as little of the way from it to the text as gives it `least`
/// contrast with the page and the field both.
fn standing_out(c: [u8; 3], p: &Palette, least: f64) -> [u8; 3] {
    let enough = |c: [u8; 3]| [p.bg, p.surface_1].iter().all(|b| contrast(c, *b) >= least);
    (0..=20)
        .map(|k| mix(c, p.text_1, f64::from(k) / 20.0))
        .find(|m| enough(*m))
        .unwrap_or(p.text_1)
}

/// `t` of the way from `a` to `b`.
fn mix(a: [u8; 3], b: [u8; 3], t: f64) -> [u8; 3] {
    // Between two bytes, so a byte: nothing is cut off.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let channel = |a: u8, b: u8| {
        let v = f64::from(a) + (f64::from(b) - f64::from(a)) * t;
        v.round().clamp(0.0, 255.0) as u8
    };
    [
        channel(a[0], b[0]),
        channel(a[1], b[1]),
        channel(a[2], b[2]),
    ]
}

/// A field's frame in `rect` for `state`, with its notch where it is wrong,
/// so that is not told by colour alone, and its ring where the keyboard is
/// in it.
pub fn shape(rect: egui::Rect, state: State) -> egui::Shape {
    let p = theme::palette();
    let (fill, stroke) = frame(&p, state);
    let mut shapes = vec![egui::Shape::Rect(egui::epaint::RectShape::new(
        rect,
        theme::RADIUS_SM,
        fill,
        stroke,
        egui::StrokeKind::Inside,
    ))];
    if state.wrong {
        // A notch in the top left corner.
        let at = rect.left_top();
        shapes.push(egui::Shape::convex_polygon(
            vec![at, at + egui::vec2(NOTCH, 0.0), at + egui::vec2(0.0, NOTCH)],
            theme::egui_color(error(&p)),
            egui::Stroke::NONE,
        ));
    }
    if state.focused {
        shapes.extend(ring_shapes(&p, rect));
    }
    egui::Shape::Vec(shapes)
}

/// How long the sides of a wrong field's notch are.
const NOTCH: f32 = 7.0;

/// The focus ring around `rect`, as `--focus-ring` draws it: a point of the
/// page's background, then two of the accent, outside the control.
fn ring_shapes(p: &Palette, rect: egui::Rect) -> [egui::Shape; 2] {
    let r = theme::RADIUS_SM;
    [
        egui::Shape::Rect(egui::epaint::RectShape::stroke(
            rect.expand(1.0),
            r + 1,
            egui::Stroke::new(1.0, theme::egui_color(p.bg)),
            egui::StrokeKind::Inside,
        )),
        egui::Shape::Rect(egui::epaint::RectShape::stroke(
            rect.expand(3.0),
            r + 3,
            egui::Stroke::new(2.0, theme::egui_color(ring(p))),
            egui::StrokeKind::Inside,
        )),
    ]
}

/// Whether the keyboard has been used to move about since the pointer was
/// last pressed: the focus ring shows only then, as a browser's
/// `:focus-visible` does, on everything but a field being typed into.
fn keyboard_moving(ctx: &egui::Context) -> bool {
    let id = egui::Id::new("focus ring: keyboard moving");
    // What came in, before any of it was taken: a list or a row of choices
    // takes its arrows.
    let moved = ctx.input(|i| {
        i.raw.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key {
                    key: egui::Key::Tab
                        | egui::Key::ArrowUp
                        | egui::Key::ArrowDown
                        | egui::Key::ArrowLeft
                        | egui::Key::ArrowRight,
                    pressed: true,
                    ..
                }
            )
        })
    });
    let pressed = ctx.input(|i| i.pointer.any_pressed());
    let now = if pressed {
        false
    } else {
        moved || ctx.data(|d| d.get_temp(id).unwrap_or(false))
    };
    ctx.data_mut(|d| d.insert_temp(id, now));
    now
}

/// Paint the focus ring around whatever has the keyboard, where it was
/// moved there with the keyboard: every control the same, a button, a box,
/// a choice or a tab. Called once a frame, after everything is drawn. A
/// field draws its own, whenever it is typed into.
pub fn paint_focus_ring(ctx: &egui::Context) {
    if !keyboard_moving(ctx) {
        return;
    }
    let Some(id) = ctx.memory(|m| m.focused()) else {
        return;
    };
    let Some(response) = ctx.read_response(id) else {
        return;
    };
    let p = theme::palette();
    let painter = ctx
        .layer_painter(response.layer_id)
        .with_clip_rect(response.interact_rect.expand(4.0));
    for shape in ring_shapes(&p, response.rect) {
        painter.add(shape);
    }
}

/// The relative luminance of `c`, as the web's contrast guidelines define it.
fn luminance(c: [u8; 3]) -> f64 {
    let channel = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(c[0]) + 0.7152 * channel(c[1]) + 0.0722 * channel(c[2])
}

/// The contrast between `a` and `b`, from 1 (none) to 21 (black on white).
fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{desktop, themes};

    /// Black on white is the most there is, and a colour on itself none.
    #[test]
    fn contrast_is_the_webs() {
        assert!((contrast([0; 3], [255; 3]) - 21.0).abs() < 1e-9);
        assert!((contrast([40, 80, 120], [40, 80, 120]) - 1.0).abs() < 1e-9);
    }

    /// How far apart `a` and `b` look, as the distance between them in
    /// Oklab: 0 the same, about 0.02 the least an eye tells apart side by
    /// side, 1 black from white.
    fn apart(a: [u8; 3], b: [u8; 3]) -> f64 {
        let lab = |c: [u8; 3]| {
            let lin = |v: u8| {
                let v = f64::from(v) / 255.0;
                if v <= 0.040_45 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
            let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
            let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
            let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
            [
                0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s,
                1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s,
                0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s,
            ]
        };
        let (a, b) = (lab(a), lab(b));
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    /// How far apart, in Oklab, the ring, the error frame and the resting
    /// frame are from each other, so none is taken for another.
    const TOLD_APART: f64 = 0.08;

    /// On every palette camcraft ships, the focus ring, the error frame and
    /// the resting frame stand out from the panel and the field they are
    /// drawn on, and from each other, by the least stated above.
    #[test]
    #[allow(clippy::expect_used)]
    fn the_ring_the_error_and_the_frame_are_seen_on_every_palette() {
        let mut palettes = vec![("camcraft".to_string(), Palette::CAMCRAFT)];
        for (name, text) in themes::BUNDLED {
            let p = desktop::palette_of(text, false).expect("a bundled theme reads");
            palettes.push(((*name).to_string(), p));
        }
        let mut wrong = Vec::new();
        for (name, p) in &palettes {
            let (ring, err, rest) = (ring(p), error(p), rest(p));
            let behind = [("bg", p.bg), ("surface_1", p.surface_1)];
            println!(
                "{name:18} ring {:.2}/{:.2} err {:.2}/{:.2} rest {:.2}/{:.2} \
                 ring-err {:.3} ring-rest {:.3} err-rest {:.3}",
                contrast(ring, p.bg),
                contrast(ring, p.surface_1),
                contrast(err, p.bg),
                contrast(err, p.surface_1),
                contrast(rest, p.bg),
                contrast(rest, p.surface_1),
                apart(ring, err),
                apart(ring, rest),
                apart(err, rest),
            );
            for (on, base) in behind {
                for (what, c, least) in [
                    ("ring", ring, SEEN),
                    ("err", err, SEEN),
                    ("rest", rest, FOUND),
                ] {
                    let got = contrast(c, base);
                    if got < least {
                        wrong.push(format!("{name}: {what} on {on} {got:.2} < {least}"));
                    }
                }
            }
            for (what, a, b) in [
                ("ring-err", ring, err),
                ("ring-rest", ring, rest),
                ("err-rest", err, rest),
            ] {
                let got = apart(a, b);
                if got < TOLD_APART {
                    wrong.push(format!("{name}: {what} {got:.3} apart < {TOLD_APART}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
