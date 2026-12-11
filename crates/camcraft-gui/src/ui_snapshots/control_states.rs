//! The states sheet: every shared control in every state it has, side by
//! side and labelled, in the dark palette, a light one and two more. Each
//! cell is drawn alone, the pointer or the keyboard on it as its caption
//! says, and the cells are laid into one picture a palette. Beside the
//! pictures it measures, from the pixels drawn, how strongly the chosen and
//! the other option of a row of choices say their words.

use super::*;
use crate::ui::{field, widgets};

/// How big a cell is, and the column of the rows' names.
const CELL: egui::Vec2 = egui::vec2(186.0, 58.0);
const NAMES: f32 = 168.0;

/// The states, as the columns: what each cell does to its control.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Doing {
    /// Nothing.
    Rest,
    /// The pointer over it, at this share of its width.
    Hover(f32),
    /// The primary button held down on it, at this share of its width.
    Press(f32),
    /// The keyboard moved onto it with Tab.
    Keys,
}

/// One column: its caption, whether the control is on (for a row of
/// choices, the second chosen), whether it is enabled, and what is done.
struct Column {
    caption: &'static str,
    on: bool,
    enabled: bool,
    doing: Doing,
}

const fn column(caption: &'static str, on: bool, enabled: bool, doing: Doing) -> Column {
    Column {
        caption,
        on,
        enabled,
        doing,
    }
}

/// The columns, the same for every row; a row leaves out those it has not.
const COLUMNS: [Column; 9] = [
    column("off / first chosen", false, true, Doing::Rest),
    column("on / second chosen", true, true, Doing::Rest),
    column("hover: off, the other", false, true, Doing::Hover(0.8)),
    column("hover: on, the chosen", false, true, Doing::Hover(0.2)),
    column("pressed", false, true, Doing::Press(0.8)),
    column("keyboard", false, true, Doing::Keys),
    column("keyboard, on", true, true, Doing::Keys),
    column("disabled", false, false, Doing::Rest),
    column("disabled, on", true, false, Doing::Rest),
];

/// The controls, as the rows.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Control {
    Units,
    YesNo,
    Toggle,
    WindowButton,
    Selectable,
    Tabs,
    Button(widgets::Variant),
    IconButton,
    Select,
    ListRow,
}

impl Control {
    const ALL: [Control; 13] = [
        Control::Units,
        Control::YesNo,
        Control::Toggle,
        Control::WindowButton,
        Control::Selectable,
        Control::Tabs,
        Control::Button(widgets::Variant::Primary),
        Control::Button(widgets::Variant::Secondary),
        Control::Button(widgets::Variant::Ghost),
        Control::Button(widgets::Variant::Danger),
        Control::IconButton,
        Control::Select,
        Control::ListRow,
    ];

    fn name(self) -> &'static str {
        match self {
            Control::Units => "segmented, two",
            Control::YesNo => "segmented, three",
            Control::Toggle => "toggle (box)",
            Control::WindowButton => "window button",
            Control::Selectable => "selectable (job tab)",
            Control::Tabs => "tabs",
            Control::Button(widgets::Variant::Primary) => "button: primary",
            Control::Button(widgets::Variant::Secondary) => "button: secondary",
            Control::Button(widgets::Variant::Ghost) => "button: ghost",
            Control::Button(widgets::Variant::Danger) => "button: danger",
            Control::IconButton => "icon button",
            Control::Select => "select",
            Control::ListRow => "list row",
        }
    }

    /// Whether it has an on and an off: a plain button has neither.
    fn has_on(self) -> bool {
        !matches!(
            self,
            Control::Button(_) | Control::IconButton | Control::Select
        )
    }
}

/// What a cell draws, and where its control was drawn.
struct Cell {
    control: Control,
    column: usize,
    units: u8,
    yes_no: Option<bool>,
    on: bool,
    tab: usize,
    select: u8,
    at: Option<egui::Rect>,
}

impl Cell {
    fn new(control: Control, column: usize) -> Self {
        let on = COLUMNS[column].on;
        Self {
            control,
            column,
            units: u8::from(on),
            yes_no: if on { Some(true) } else { None },
            on,
            tab: usize::from(on),
            select: 0,
            at: None,
        }
    }
}

/// The control of `c`, drawn: its response.
fn draw(ui: &mut egui::Ui, c: &mut Cell) -> egui::Response {
    match c.control {
        Control::Units => choice::segmented(ui, &mut c.units, &[(0, "millimetres"), (1, "inches")]),
        Control::YesNo => choice::segmented(
            ui,
            &mut c.yes_no,
            &[(None, "Not said"), (Some(true), "Yes"), (Some(false), "No")],
        ),
        Control::Toggle => choice::toggle(ui, &mut c.on, "flood the cut"),
        // Where these were drawn is what a cell needs of them.
        Control::WindowButton => {
            ui.scope(|ui| {
                crate::properties::window_button(ui, c.on, "Machines", "the machine library");
            })
            .response
        }
        Control::Selectable => selectable(ui, c.on, "rail-jig"),
        Control::Tabs => {
            ui.scope(|ui| {
                widgets::tabs(
                    ui,
                    &mut c.tab,
                    &[
                        widgets::Tab::new("Models").count(2),
                        widgets::Tab::new("Position"),
                    ],
                );
            })
            .response
        }
        Control::Button(variant) => {
            widgets::button(ui, variant, widgets::Size::Sm, None, "Generate")
        }
        Control::IconButton => widgets::icon_button(ui, widgets::Icon::Copy, "Duplicate"),
        Control::Select => choice::select(ui, "cell-select", &mut c.select, &[0, 1], |k| {
            ["Router", "Small mill"][usize::from(*k)]
        }),
        Control::ListRow => {
            let (rect, r) = ui.allocate_exact_size(egui::vec2(160.0, 26.0), egui::Sense::click());
            widgets::list_row_background(ui, rect, c.on, r.hovered());
            ui.painter().text(
                rect.left_center() + egui::vec2(10.0, 0.0),
                egui::Align2::LEFT_CENTER,
                "6 mm flat end mill",
                egui::FontId::proportional(crate::ui::theme::TEXT_BASE),
                crate::ui::theme::egui_color(crate::ui::theme::text_1()),
            );
            r
        }
    }
}

/// A job's tab, a tool library's source: a word lit while it is the one
/// chosen.
fn selectable(ui: &mut egui::Ui, on: bool, text: &str) -> egui::Response {
    widgets::lit_button(ui, on, text, crate::ui::theme::TEXT_BASE, None)
}

/// Whether `control` has a cell in `column`.
fn has(control: Control, column: usize) -> bool {
    let c = &COLUMNS[column];
    let two_states = control.has_on();
    match c.doing {
        // Only what has an on has a second state at rest.
        Doing::Rest if c.on => two_states,
        Doing::Hover(x) if x < 0.5 => two_states,
        Doing::Keys if c.on => two_states && control != Control::ListRow,
        Doing::Keys => control != Control::ListRow,
        Doing::Press(_) => control != Control::Tabs,
        _ => true,
    }
}

/// Draw the cell in the harness, as its column says, and picture it.
fn shot(h: &mut Harness<'_, Cell>, control: Control, column: usize) -> Option<image::RgbaImage> {
    // Nothing left of the last: the pointer gone and let go, nothing has
    // the keyboard.
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: egui::pos2(1.0, 1.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.input_mut().events.push(egui::Event::PointerGone);
    h.ctx.memory_mut(|m| {
        if let Some(f) = m.focused() {
            m.surrender_focus(f);
        }
    });
    // No list left open from the cell before.
    egui::Popup::close_all(&h.ctx);
    *h.state_mut() = Cell::new(control, column);
    h.run_steps(3);
    let at = h.state().at?;
    let x = |share: f32| egui::pos2(at.left() + at.width() * share, at.center().y);
    match COLUMNS[column].doing {
        Doing::Rest => {}
        Doing::Hover(share) => {
            h.input_mut()
                .events
                .push(egui::Event::PointerMoved(x(share)));
        }
        Doing::Press(share) => {
            h.input_mut()
                .events
                .push(egui::Event::PointerMoved(x(share)));
            h.run_steps(1);
            h.input_mut().events.push(egui::Event::PointerButton {
                pos: x(share),
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            });
        }
        Doing::Keys => h.key_press(egui::Key::Tab),
    }
    h.run_steps(3);
    h.render().ok()
}

/// A picture of `text` alone, as a row's name.
fn name_shot(h: &mut Harness<'_, Cell>, text: &str) -> Option<image::RgbaImage> {
    NAME.with(|n| *n.borrow_mut() = Some(text.to_string()));
    h.input_mut().events.push(egui::Event::PointerGone);
    h.run_steps(3);
    let image = h.render().ok();
    NAME.with(|n| *n.borrow_mut() = None);
    image
}

thread_local! {
    /// The row's name a cell shows in place of a control, while it is set.
    static NAME: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// The sheet for the palette now: every row, every cell.
fn sheet(h: &mut Harness<'_, Cell>) -> Option<image::RgbaImage> {
    let scale = h.ctx.pixels_per_point();
    let (cw, ch) = (to_px(CELL.x, scale), to_px(CELL.y, scale));
    let names = to_px(NAMES, scale);
    let cols = u32::try_from(COLUMNS.len()).unwrap_or(0);
    let rows = u32::try_from(Control::ALL.len()).unwrap_or(0);
    let mut out = image::RgbaImage::new(names + cols * cw, rows * ch);
    let ground = crate::ui::theme::surface_1();
    for p in out.pixels_mut() {
        *p = image::Rgba([ground[0], ground[1], ground[2], 255]);
    }
    for (row, control) in Control::ALL.into_iter().enumerate() {
        let y = u32::try_from(row).unwrap_or(0) * ch;
        if let Some(img) = name_shot(h, control.name()) {
            paste(&mut out, &img, 0, y, names);
        }
        for column in 0..COLUMNS.len() {
            if !has(control, column) {
                continue;
            }
            if let Some(img) = shot(h, control, column) {
                let x = names + u32::try_from(column).unwrap_or(0) * cw;
                paste(&mut out, &img, x, y, cw);
            }
        }
    }
    Some(out)
}

fn to_px(points: f32, scale: f32) -> u32 {
    // A few hundred points: it fits.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let px = (points * scale).round() as u32;
    px
}

/// `img`'s left `width` pixels laid over `out` at `x`, `y`, what is clear in
/// it showing the sheet's ground.
fn paste(out: &mut image::RgbaImage, img: &image::RgbaImage, x: u32, y: u32, width: u32) {
    for (px, py, p) in img.enumerate_pixels() {
        if px < width && x + px < out.width() && y + py < out.height() {
            let under = *out.get_pixel(x + px, y + py);
            let a = u16::from(p[3]);
            let mix = |k: usize| {
                let v = (u16::from(p[k]) * a + u16::from(under[k]) * (255 - a)) / 255;
                u8::try_from(v).unwrap_or(u8::MAX)
            };
            out.put_pixel(x + px, y + py, image::Rgba([mix(0), mix(1), mix(2), 255]));
        }
    }
}

/// How strongly each option of a row of two says its words, from the
/// pixels: the contrast of its text with its own fill, the chosen's and the
/// other's.
fn words_said(h: &mut Harness<'_, Cell>) -> Option<(f64, f64)> {
    let image = shot(h, Control::Units, 0)?;
    let scale = h.ctx.pixels_per_point();
    let piece = |label: &str| -> Option<egui::Rect> {
        h.query_all_by_label(label).next().map(|n| n.rect())
    };
    let chosen = piece("millimetres")?;
    let other = piece("inches")?;
    Some((
        strength(&image, chosen, scale),
        strength(&image, other, scale),
    ))
}

/// The contrast of the words in `rect` of `image` with their ground: the
/// colour most of `rect` is, and the pixel in it furthest from that.
fn strength(image: &image::RgbaImage, rect: egui::Rect, scale: f32) -> f64 {
    let r = rect.shrink(2.0);
    let mut seen = std::collections::HashMap::<[u8; 3], usize>::new();
    let mut pixels = Vec::new();
    for y in to_px(r.top(), scale)..to_px(r.bottom(), scale) {
        for x in to_px(r.left(), scale)..to_px(r.right(), scale) {
            if let Some(p) = image.get_pixel_checked(x, y) {
                let c = [p[0], p[1], p[2]];
                *seen.entry(c).or_default() += 1;
                pixels.push(c);
            }
        }
    }
    let Some(ground) = seen.into_iter().max_by_key(|(_, n)| *n).map(|(c, _)| c) else {
        return 0.0;
    };
    pixels
        .into_iter()
        .map(|c| contrast(c, ground))
        .fold(1.0, f64::max)
}

/// The web's contrast between two colours, 1 to 21.
fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let lum = |c: [u8; 3]| {
        let ch = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c[0]) + 0.7152 * ch(c[1]) + 0.0722 * ch(c[2])
    };
    let (la, lb) = (lum(a), lum(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Every shared control in every state, side by side and labelled, on the
/// design system's palette, a light one, a dark one of other colours and a
/// light one whose accent is pale: the picture a control's look is judged
/// by. Printed beside each, how strongly a row of two's chosen option and
/// the other say their words, measured from the pixels.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn control_states() {
    let fonts_loaded = |ui: &egui::Ui| {
        ui.ctx()
            .fonts(|f| f.definitions().font_data.contains_key("plex"))
    };
    let mut h = Harness::builder()
        .with_size(CELL)
        .wgpu_setup(graphics())
        .build_ui_state(
            move |ui, c: &mut Cell| {
                if !fonts_loaded(ui) {
                    return;
                }
                ui.set_min_size(ui.available_size());
                if let Some(name) = NAME.with(|n| n.borrow().clone()) {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(name)
                            .size(crate::ui::theme::TEXT_SM)
                            .color(crate::ui::theme::egui_color(crate::ui::theme::text_1())),
                    );
                    return;
                }
                ui.add_space(2.0);
                ui.label(widgets::hint_text(COLUMNS[c.column].caption).size(10.0));
                ui.add_space(2.0);
                let enabled = COLUMNS[c.column].enabled;
                let r = ui
                    .add_enabled_ui(enabled, |ui| {
                        ui.horizontal(|ui| {
                            ui.add_space(8.0);
                            draw(ui, c)
                        })
                        .inner
                    })
                    .inner;
                c.at = Some(r.rect);
                field::paint_focus_ring(ui.ctx());
            },
            Cell::new(Control::Units, 0),
        );
    crate::ui::theme::apply(&h.ctx);
    h.run_steps(3);
    let bundled = |name: &str| {
        let (_, colors) = crate::ui::themes::BUNDLED
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap();
        crate::ui::desktop::palette_of(colors, false).unwrap()
    };
    for (name, palette) in [
        ("camcraft", crate::ui::theme::Palette::CAMCRAFT),
        ("catppuccin_latte", bundled("catppuccin-latte")),
        ("tokyo_night", bundled("tokyo-night")),
        ("rose_pine", bundled("rose-pine")),
    ] {
        crate::ui::theme::set_palette(&h.ctx, palette);
        h.run_steps(3);
        if let Some((chosen, other)) = words_said(&mut h) {
            println!(
                "{name}: a row of two's words, against their own fill: chosen {chosen:.2}:1, the other {other:.2}:1"
            );
        }
        let Some(image) = sheet(&mut h) else {
            println!("skipped control_states_{name}: could not render");
            continue;
        };
        let path = output_dir().join(format!("control_states_{name}.png"));
        image.save(&path).unwrap();
        println!("wrote {}", path.display());
    }
    crate::ui::theme::set_palette(&h.ctx, crate::ui::theme::Palette::CAMCRAFT);
}
