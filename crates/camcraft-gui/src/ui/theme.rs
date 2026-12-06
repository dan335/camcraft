//! The CamCraft Design System, for egui.
//!
//! Source: claude.ai/design project "CamCraft Design System", copied into
//! `design/system/` beside this crate. The values here mirror its tokens, and the
//! tests read the copied CSS to hold them to it. Re-copy when the design system
//! changes; do not invent values here.
//!
//! [`apply`] turns them into egui's style, fonts included, so every window gets
//! the system's graphite surfaces, hairline borders, sharp corners and amber
//! selection without asking. The components built on top are in `widgets.rs`.

use camcraft_core::path::toolpath::MoveRole;
use std::sync::{PoisonError, RwLock};

use eframe::egui;

/// `--gray-0`, the page background: near-black graphite, like a machine enclosure.
pub const BG: [u8; 3] = [0x0B, 0x0C, 0x0E];
/// `--gray-1`: `--surface-1`, panels.
pub const GRAY_1: [u8; 3] = [0x11, 0x12, 0x16];
/// `--gray-2`: `--surface-2`, cards and windows.
pub const GRAY_2: [u8; 3] = [0x17, 0x18, 0x1D];
/// `--gray-3`: `--surface-3`, controls at rest.
pub const GRAY_3: [u8; 3] = [0x1F, 0x21, 0x27];
/// `--gray-4`: `--surface-raised` and `--border`.
pub const GRAY_4: [u8; 3] = [0x2A, 0x2D, 0x35];
/// `--gray-6`: `--text-4`, and the part as the help's figures and the stock
/// panel's sketch draw it.
pub const GRAY_6: [u8; 3] = [0x58, 0x5D, 0x6A];
/// `--gray-7`: neutral. Retracts, because a safe move should not compete for
/// attention, and the stock outline.
pub const GRAY_7: [u8; 3] = [0x8B, 0x90, 0x9D];
/// The part in the view: `--gray-7`, a mid grey the light rig models, as the
/// material is before it is compared with the part.
pub const PART: [u8; 3] = GRAY_7;
/// `--gray-9`: `--text-1`.
pub const GRAY_9: [u8; 3] = [0xE6, 0xE8, 0xEE];
/// `--gray-10`: near-white. An unresolved link, which is exactly "unclassified".
pub const GRAY_10: [u8; 3] = [0xF7, 0xF8, 0xFA];
/// `--path-cut`.
pub const PATH_CUT: [u8; 3] = [0x5B, 0xE3, 0x7A];
/// `--path-rapid`.
pub const PATH_RAPID: [u8; 3] = [0xFF, 0x5C, 0x5C];
/// `--path-plunge`.
pub const PATH_PLUNGE: [u8; 3] = [0xF5, 0xA5, 0x24];
/// `--path-lead`, also used for ramps.
pub const PATH_LEAD: [u8; 3] = [0x4F, 0xD1, 0xFF];
/// A pass being worked out, drawn before it is linked: the cut's green,
/// quieter, as it is not yet what will be cut.
pub const PATH_PREVIEW: [u8; 3] = [0x3A, 0x94, 0x50];
/// `--amber-5`, the accent: the spindle-warning colour. The cutter is drawn in it,
/// and material left above the part at its thickest.
pub const AMBER_5: [u8; 3] = [0xF5, 0xA5, 0x24];
/// `--amber-3`: highlight on amber.
pub const AMBER_3: [u8; 3] = [0xFF, 0xE1, 0xA3];
/// `--amber-6`, the accent pressed.
pub const AMBER_6: [u8; 3] = [0xD9, 0x8A, 0x0F];
/// `--amber-7`: material only just left above the part.
pub const AMBER_7: [u8; 3] = [0x8A, 0x58, 0x06];
/// `--err`: material cut below the part.
pub const ERR: [u8; 3] = [0xFF, 0x5C, 0x5C];
/// `--ok`.
pub const OK: [u8; 3] = [0x5B, 0xE3, 0x7A];
/// `--warn`.
pub const WARN: [u8; 3] = [0xF5, 0xA5, 0x24];
/// `--gray-5`: the block where the part is not, and `--border-strong`.
pub const GRAY_5: [u8; 3] = [0x3A, 0x3E, 0x48];
/// `--gray-8`: material finished to the part, and `--text-2`.
pub const GRAY_8: [u8; 3] = [0xB9, 0xBD, 0xC7];
/// Material as playback shows it, before it is compared with the part:
/// `--gray-7`, a mid grey that shading turns into machined metal.
pub const MATERIAL: [u8; 3] = GRAY_7;

/// How a surface in the view takes the light, as a physically based material
/// has it: from 0 (a mirror) to 1 (chalk), and from 0 (plastic, wood) to 1
/// (metal).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finish {
    pub roughness: f32,
    pub metalness: f32,
}

impl Finish {
    /// As the shaders read it.
    pub fn uniform(self) -> [f32; 4] {
        [self.roughness, self.metalness, 0.0, 0.0]
    }
}

/// The part: satin, as dcpwood's printed parts are.
pub const PART_FINISH: Finish = Finish {
    roughness: 0.62,
    metalness: 0.0,
};
/// The material: a little smoother than the part, as wood or plastic stock on
/// a router is.
pub const MATERIAL_FINISH: Finish = Finish {
    roughness: 0.5,
    metalness: 0.0,
};
/// What is drawn over the part to point something out: picks, planes, the
/// cutter. Matte, so no highlight competes with what it shows.
pub const MARK_FINISH: Finish = Finish {
    roughness: 1.0,
    metalness: 0.0,
};
/// What is picked in the view: the accent, as the design system gives selection.
pub const SELECTED: [u8; 3] = AMBER_5;
/// What is under the pointer, ready to pick: `--accent-hover`.
pub const HOVER: [u8; 3] = AMBER_3;
/// The boundary an operation is kept to: `--accent-press`, a step darker than
/// what is picked, so the outline reads as derived from the picks.
pub const BOUNDARY: [u8; 3] = AMBER_6;
/// Where the tool's centre may go against the boundary: `--accent`, thin, so the
/// boundary itself stays the line that reads first.
pub const BOUNDARY_LIMIT: [u8; 3] = AMBER_5;
/// Hatching over what the tool cuts outside the part: the darkest amber, thin,
/// so the part and the lines over it still read through.
pub const CHANNEL: [u8; 3] = AMBER_7;
/// What could be picked into a setup but is not in it: its models and stock,
/// drawn faintly while they are being picked.
pub const GHOST: [u8; 3] = GRAY_8;
/// A fixture in the view, a clamp, screw or vise standing on the table, and
/// the outline of its clearance: a muted violet, a colour of its own, read as
/// neither the part nor the material, which are grey, nor any move, pick or
/// plane, which are green, red, blue and amber. The design system has no
/// token for it.
pub const FIXTURE: [u8; 3] = [0x9A, 0x7C, 0xE0];
/// How much of its colour a line that is only a hint about something, not
/// geometry, shows over the view's ground, laid over it as one solid colour
/// ([`faint`]): the grain on a stock's underside, which is the stock's outline
/// this share of the way from the background, so on any palette, dark or
/// light, it reads fainter than the outline and still shows.
pub const HINT: f32 = 0.4;

/// `color` as a line that is only a hint draws it: [`HINT`] of the way from
/// the view's background in the palette now ([`bg`]) to it.
pub fn faint(color: [u8; 3]) -> [u8; 3] {
    mix(bg(), color, HINT)
}
/// A face an operation machines, tinted over the part on its Geometry tab:
/// `--path-cut`, as what is cut there.
pub const MACHINED: [u8; 3] = PATH_CUT;
/// A face an operation keeps clear of: `--path-lead`, a blue told from the
/// cut's green by every eye, and from the amber of what is picked.
pub const AVOIDED: [u8; 3] = PATH_LEAD;
/// The work zero's X axis. X red, Y green and Z blue, as CAD draws them, taken from
/// the path palette so they sit in the same family.
pub const AXIS_X: [u8; 3] = PATH_RAPID;
/// The work zero's Y axis.
pub const AXIS_Y: [u8; 3] = PATH_CUT;
/// The work zero's Z axis.
pub const AXIS_Z: [u8; 3] = PATH_LEAD;

/// A colour at some opacity, as the tokens give the subtle tints and overlays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tint {
    pub rgb: [u8; 3],
    pub alpha: f32,
}

impl Tint {
    /// For egui, which blends it over whatever is under it.
    pub fn color(self) -> egui::Color32 {
        // A fraction of 255, so it fits.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let a = (self.alpha * 255.0).round() as u8;
        let [r, g, b] = self.rgb;
        egui::Color32::from_rgba_unmultiplied(r, g, b, a)
    }

    /// Laid over `base`, as one solid colour: for egui's fills that are not blended.
    pub fn over(self, base: [u8; 3]) -> [u8; 3] {
        mix(base, self.rgb, self.alpha)
    }
}

/// `a` a fraction `t` of the way to `b`, as one solid colour.
pub fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let mut out = a;
    for (o, (x, y)) in out.iter_mut().zip(a.into_iter().zip(b)) {
        let mixed = f32::from(x) + (f32::from(y) - f32::from(x)) * t;
        // Between two bytes, so it fits.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let byte = mixed.round() as u8;
        *o = byte;
    }
    out
}

/// The colours the window itself is drawn in: its surfaces, hairlines, text,
/// accent, and those that say how something stands. The design system's own
/// ([`Palette::CAMCRAFT`]), or the desktop's theme ([`crate::ui::desktop`]).
/// What the view draws with a meaning (moves, axes, picks, the material) keeps
/// the system's colours whatever the theme: they say what something is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// Dark or light: what egui's own look starts from, and which way the
    /// overlays shade.
    pub dark: bool,
    /// `--gray-0`: the page, and the view behind the part.
    pub bg: [u8; 3],
    /// `--surface-1`: panels, and the inside of fields.
    pub surface_1: [u8; 3],
    /// `--surface-2`: cards and windows, a step up from the panel they sit on.
    pub surface_2: [u8; 3],
    /// `--surface-3`: controls at rest.
    pub surface_3: [u8; 3],
    /// `--surface-raised`: open menus.
    pub surface_raised: [u8; 3],
    /// `--border`: the hairlines that do the structural work.
    pub border: [u8; 3],
    /// `--border-strong`: around controls.
    pub border_strong: [u8; 3],
    /// `--text-1`: what is read first.
    pub text_1: [u8; 3],
    /// `--text-2`.
    pub text_2: [u8; 3],
    /// `--text-3`: labels, and what explains.
    pub text_3: [u8; 3],
    /// `--text-4`: the quietest, as what is not given.
    pub text_4: [u8; 3],
    /// `--accent`: primary actions, focus, what is selected.
    pub accent: [u8; 3],
    /// `--accent-hover`.
    pub accent_hover: [u8; 3],
    /// `--accent-press`.
    pub accent_press: [u8; 3],
    /// `--ok`.
    pub ok: [u8; 3],
    /// `--warn`.
    pub warn: [u8; 3],
    /// `--err`.
    pub err: [u8; 3],
}

impl Palette {
    /// The design system's: graphite and amber.
    pub const CAMCRAFT: Self = Self {
        dark: true,
        bg: BG,
        surface_1: GRAY_1,
        surface_2: GRAY_2,
        surface_3: GRAY_3,
        surface_raised: GRAY_4,
        border: GRAY_4,
        border_strong: GRAY_5,
        text_1: GRAY_9,
        text_2: GRAY_8,
        text_3: GRAY_7,
        text_4: GRAY_6,
        accent: AMBER_5,
        accent_hover: AMBER_3,
        accent_press: AMBER_6,
        ok: OK,
        warn: WARN,
        err: ERR,
    };

    /// What overlays shade with: white over a dark palette, black over a light.
    fn overlay(&self) -> [u8; 3] {
        if self.dark { [255; 3] } else { [0; 3] }
    }

    /// `--accent-subtle`: the accent at 12%, behind the folder that is selected.
    pub fn accent_subtle(&self) -> Tint {
        Tint {
            rgb: self.accent,
            alpha: 0.12,
        }
    }

    /// `--selection`: the accent at 25%, behind what is selected.
    pub fn selection(&self) -> Tint {
        Tint {
            rgb: self.accent,
            alpha: 0.25,
        }
    }

    /// `--hover-overlay`: 5%, over a neutral control under the pointer.
    pub fn hover_overlay(&self) -> Tint {
        Tint {
            rgb: self.overlay(),
            alpha: 0.05,
        }
    }

    /// `--press-overlay`: 9%, over a control being pressed.
    pub fn press_overlay(&self) -> Tint {
        Tint {
            rgb: self.overlay(),
            alpha: 0.09,
        }
    }

    /// `--err-subtle`: behind a destructive button.
    pub fn err_subtle(&self) -> Tint {
        Tint {
            rgb: self.err,
            alpha: 0.12,
        }
    }

    /// `--grid-line`: the 24 px CAD grid behind viewport-like areas.
    pub fn grid_line(&self) -> Tint {
        Tint {
            rgb: self.overlay(),
            alpha: 0.04,
        }
    }

    /// `--grid-line-major`: every fourth line of the grid.
    pub fn grid_line_major(&self) -> Tint {
        Tint {
            rgb: self.overlay(),
            alpha: 0.08,
        }
    }
}

/// The palette the window is drawn in now.
static PALETTE: RwLock<Palette> = RwLock::new(Palette::CAMCRAFT);

/// The palette the window is drawn in now.
pub fn palette() -> Palette {
    *PALETTE.read().unwrap_or_else(PoisonError::into_inner)
}

/// Draw the window in `palette` from now on, egui's own look with it.
pub fn set_palette(ctx: &egui::Context, palette: Palette) {
    *PALETTE.write().unwrap_or_else(PoisonError::into_inner) = palette;
    paint(ctx, &palette);
    ctx.request_repaint();
}

/// egui's own look in `palette`, dark or light, in every theme it has.
fn paint(ctx: &egui::Context, palette: &Palette) {
    ctx.set_theme(if palette.dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    ctx.all_styles_mut(|style| style.visuals = visuals(palette));
}

/// Each colour of the palette now, by its name there.
macro_rules! palette_colours {
    ($($name:ident),* $(,)?) => {
        $(
            #[doc = concat!("The palette's `", stringify!($name), "` now ([`Palette`]).")]
            pub fn $name() -> [u8; 3] {
                palette().$name
            }
        )*
    };
}

palette_colours!(
    bg,
    surface_1,
    surface_2,
    surface_3,
    surface_raised,
    border,
    border_strong,
    text_1,
    text_2,
    text_3,
    text_4,
    accent,
    accent_hover,
    accent_press,
    ok,
    warn,
    err,
);

/// Each tint of the palette now, by its name there.
macro_rules! palette_tints {
    ($($name:ident),* $(,)?) => {
        $(
            #[doc = concat!("The palette's `", stringify!($name), "` now ([`Palette`]).")]
            pub fn $name() -> Tint {
                palette().$name()
            }
        )*
    };
}

palette_tints!(
    accent_subtle,
    selection,
    hover_overlay,
    press_overlay,
    err_subtle,
    grid_line,
    grid_line_major,
);

/// `--text-xs`, from `tokens/typography.css`: captions, and the uppercase labels
/// over cards and table columns.
pub const TEXT_XS: f32 = 11.0;
/// `--text-sm`: small print.
pub const TEXT_SM: f32 = 12.0;
/// `--text-base`: body text, buttons, fields.
pub const TEXT_BASE: f32 = 14.0;
/// `--text-md`: section headings.
pub const TEXT_MD: f32 = 16.0;
/// `--text-lg`: the wordmark, where a logo would go.
pub const TEXT_LG: f32 = 20.0;
/// `--tracking-wide`, in ems: the spread of the uppercase labels.
pub const TRACKING_WIDE: f32 = 0.06;

/// `--space-1`, from `tokens/spacing.css`.
pub const SPACE_1: f32 = 2.0;
/// `--space-2`.
pub const SPACE_2: f32 = 4.0;
/// `--space-3`: between related controls.
pub const SPACE_3: f32 = 8.0;
/// `--space-4`.
pub const SPACE_4: f32 = 12.0;
/// `--space-5`: inside a card.
pub const SPACE_5: f32 = 16.0;
/// `--space-6`: between groups.
pub const SPACE_6: f32 = 24.0;
/// `--control-sm`: dense controls, as in an inspector's rows.
pub const CONTROL_SM: f32 = 24.0;
/// `--control-md`: toolbar buttons.
pub const CONTROL_MD: f32 = 28.0;
/// The gap between the rows of a form or a grid of fields: ours, not one of
/// the system's tokens.
pub const ROW_GAP: f32 = 6.0;
/// `--sidebar`: the left sidebar.
pub const SIDEBAR: f32 = 260.0;
/// `--panel`: the right inspector.
pub const PANEL: f32 = 320.0;
/// `--grid-size`: the CAD grid's spacing.
pub const GRID_SIZE: f32 = 24.0;

/// `--radius-sm`, from `tokens/effects.css`: everything, by default.
pub const RADIUS_SM: u8 = 2;
/// `--radius-lg`: dialogs and windows, the most the system rounds anything.
pub const RADIUS_LG: u8 = 4;

/// A named text style for captions: monospace at `--text-xs`, for figures and
/// notes drawn small, as over the view and on a tool's picture.
pub const CAPTION: &str = "caption";

/// IBM Plex Sans at 500, for labels and tabs: egui has no font weights, so each
/// weight is a family of its own.
pub const MEDIUM: &str = "medium";
/// IBM Plex Sans at 600, for headings.
pub const SEMIBOLD: &str = "semibold";
/// Fira Code at 500.
pub const MONO_MEDIUM: &str = "mono-medium";

/// The system's typefaces, bundled so nothing is fetched and the app looks the
/// same everywhere. Lucide comes last in every family, so an icon's codepoint
/// draws wherever text does.
fn fonts() -> egui::FontDefinitions {
    use egui::{FontData, FontFamily};
    use std::sync::Arc;
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        (
            "plex",
            &include_bytes!("../../assets/fonts/IBMPlexSans-Regular.ttf")[..],
        ),
        (
            "plex-medium",
            include_bytes!("../../assets/fonts/IBMPlexSans-Medium.ttf"),
        ),
        (
            "plex-semibold",
            include_bytes!("../../assets/fonts/IBMPlexSans-SemiBold.ttf"),
        ),
        (
            "fira",
            include_bytes!("../../assets/fonts/FiraCode-Regular.ttf"),
        ),
        (
            "fira-medium",
            include_bytes!("../../assets/fonts/FiraCode-Medium.ttf"),
        ),
        (
            "lucide",
            include_bytes!("../../assets/fonts/lucide-subset.ttf"),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    // egui's own fonts stay behind ours, for the symbols Plex and Fira lack.
    let fallback = |first: &str, family: &FontFamily, fonts: &egui::FontDefinitions| {
        let mut list = vec![first.to_string()];
        list.extend(fonts.families.get(family).cloned().unwrap_or_default());
        list.push("lucide".into());
        list
    };
    let sans = fallback("plex", &FontFamily::Proportional, &fonts);
    let mono = fallback("fira", &FontFamily::Monospace, &fonts);
    let medium = fallback("plex-medium", &FontFamily::Proportional, &fonts);
    let semibold = fallback("plex-semibold", &FontFamily::Proportional, &fonts);
    let mono_medium = fallback("fira-medium", &FontFamily::Monospace, &fonts);
    fonts.families.insert(FontFamily::Proportional, sans);
    fonts.families.insert(FontFamily::Monospace, mono);
    fonts
        .families
        .insert(FontFamily::Name(MEDIUM.into()), medium);
    fonts
        .families
        .insert(FontFamily::Name(SEMIBOLD.into()), semibold);
    fonts
        .families
        .insert(FontFamily::Name(MONO_MEDIUM.into()), mono_medium);
    fonts
}

/// One state of the controls: its fill and text over the system's hairline.
fn widget(fill: [u8; 3], stroke: [u8; 3], text: [u8; 3]) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        bg_fill: egui_color(fill),
        weak_bg_fill: egui_color(fill),
        bg_stroke: egui::Stroke::new(1.0, egui_color(stroke)),
        corner_radius: egui::CornerRadius::same(RADIUS_SM),
        fg_stroke: egui::Stroke::new(1.0, egui_color(text)),
        // The system changes a control's shade on hover and press, never its size.
        expansion: 0.0,
    }
}

/// The system's look in `p`, as egui's visuals.
fn visuals(p: &Palette) -> egui::Visuals {
    let mut v = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.widgets.noninteractive = widget(p.surface_1, p.border, p.text_2);
    v.widgets.inactive = widget(p.surface_3, p.border_strong, p.text_1);
    v.widgets.hovered = widget(
        p.hover_overlay().over(p.surface_3),
        p.border_strong,
        p.text_1,
    );
    v.widgets.active = widget(
        p.press_overlay().over(p.surface_3),
        p.border_strong,
        p.text_1,
    );
    v.widgets.open = widget(p.surface_raised, p.border_strong, p.text_1);
    v.weak_text_color = Some(egui_color(p.text_3));
    // Amber behind what is selected, and around the field being typed in: the
    // system's `--selection` and `--border-focus`.
    v.selection.bg_fill = p.selection().color();
    v.selection.stroke = egui::Stroke::new(1.0, egui_color(p.accent));
    v.hyperlink_color = egui_color(p.accent);
    v.faint_bg_color = egui_color(p.surface_2);
    v.extreme_bg_color = egui_color(p.surface_1);
    v.text_edit_bg_color = Some(egui_color(p.surface_1));
    v.code_bg_color = egui_color(p.surface_2);
    v.warn_fg_color = egui_color(p.warn);
    v.error_fg_color = egui_color(p.err);
    v.panel_fill = egui_color(p.surface_1);
    v.window_fill = egui_color(p.surface_2);
    v.window_stroke = egui::Stroke::new(1.0, egui_color(p.border_strong));
    v.window_corner_radius = egui::CornerRadius::same(RADIUS_LG);
    v.menu_corner_radius = egui::CornerRadius::same(RADIUS_SM);
    // `--shadow-dialog` and `--shadow-popover`; their 1 px ring is the stroke.
    v.window_shadow = egui::Shadow {
        offset: [0, 24],
        blur: 64,
        spread: 0,
        color: egui::Color32::from_black_alpha(if p.dark { 179 } else { 60 }),
    };
    v.popup_shadow = egui::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: egui::Color32::from_black_alpha(if p.dark { 153 } else { 45 }),
    };
    v.window_highlight_topmost = false;
    v.collapsing_header_frame = false;
    v.disabled_alpha = 0.4;
    v
}

/// The system's spacing, as egui's: dense, a desktop tool rather than a website.
fn spacing(s: &mut egui::style::Spacing) {
    s.item_spacing = egui::vec2(SPACE_3, 6.0);
    s.button_padding = egui::vec2(SPACE_3, SPACE_1);
    s.interact_size = egui::vec2(40.0, CONTROL_SM);
    s.indent = SPACE_5;
    s.window_margin = egui::Margin::same(12);
    s.menu_margin = egui::Margin::same(4);
    s.icon_width = 14.0;
    s.icon_width_inner = 8.0;
}

/// Set the design system on every theme egui has, fonts and all, in the
/// palette now ([`palette`]), so it holds whatever the OS prefers. Called
/// once, when the app starts; [`set_palette`] changes the colours after.
pub fn apply(ctx: &egui::Context) {
    use egui::{FontFamily, FontId, TextStyle};
    ctx.set_fonts(fonts());
    paint(ctx, &palette());
    ctx.all_styles_mut(|style| {
        spacing(&mut style.spacing);
        style.text_styles = [
            (
                TextStyle::Small,
                FontId::new(TEXT_SM, FontFamily::Proportional),
            ),
            (
                TextStyle::Body,
                FontId::new(TEXT_BASE, FontFamily::Proportional),
            ),
            (
                TextStyle::Button,
                FontId::new(TEXT_BASE, FontFamily::Proportional),
            ),
            (
                TextStyle::Heading,
                FontId::new(TEXT_MD, FontFamily::Name(SEMIBOLD.into())),
            ),
            (
                TextStyle::Monospace,
                FontId::new(TEXT_BASE, FontFamily::Monospace),
            ),
            (
                TextStyle::Name(CAPTION.into()),
                FontId::new(TEXT_XS, FontFamily::Monospace),
            ),
        ]
        .into();
    });
}

/// The font for a named or built-in text style, as the current style sets it.
///
/// A style that has not been set, as before [`apply`] has run, falls back to the
/// scale rather than failing: egui's own lookup panics on a missing style.
pub fn font(style: &eframe::egui::Style, text: eframe::egui::TextStyle) -> eframe::egui::FontId {
    use eframe::egui::{FontFamily, FontId, TextStyle};
    if let Some(f) = style.text_styles.get(&text) {
        return f.clone();
    }
    match text {
        TextStyle::Name(ref n) if n.as_ref() == CAPTION => {
            FontId::new(TEXT_XS, FontFamily::Monospace)
        }
        TextStyle::Monospace => FontId::new(TEXT_BASE, FontFamily::Monospace),
        TextStyle::Small => FontId::new(TEXT_SM, FontFamily::Proportional),
        TextStyle::Heading => FontId::new(TEXT_MD, FontFamily::Proportional),
        _ => FontId::new(TEXT_BASE, FontFamily::Proportional),
    }
}

/// The caption font, as the current style sets it.
pub fn caption(style: &eframe::egui::Style) -> eframe::egui::FontId {
    font(style, eframe::egui::TextStyle::Name(CAPTION.into()))
}

/// Every role, in the order the controls list them.
pub const ROLES: [MoveRole; 8] = [
    MoveRole::Cut,
    MoveRole::Rapid,
    MoveRole::Plunge,
    MoveRole::Retract,
    MoveRole::Lead,
    MoveRole::Ramp,
    MoveRole::Transition,
    MoveRole::Link,
];

/// A role's colour, as the design system gives it.
pub fn role_srgb(role: MoveRole) -> [u8; 3] {
    match role {
        MoveRole::Cut => PATH_CUT,
        MoveRole::Rapid => PATH_RAPID,
        MoveRole::Plunge => PATH_PLUNGE,
        // Leads, ramps and transitions share one colour.
        MoveRole::Lead | MoveRole::Ramp | MoveRole::Transition => PATH_LEAD,
        MoveRole::Retract => GRAY_7,
        MoveRole::Link => GRAY_10,
    }
}

/// A role's name, as a person would say it.
pub fn role_name(role: MoveRole) -> &'static str {
    match role {
        MoveRole::Cut => "cut",
        MoveRole::Rapid => "rapid",
        MoveRole::Plunge => "plunge",
        MoveRole::Retract => "retract",
        MoveRole::Lead => "lead",
        MoveRole::Ramp => "ramp",
        MoveRole::Transition => "transition",
        MoveRole::Link => "link",
    }
}

/// The role's bit in a visibility mask, and its index in [`ROLES`].
pub fn role_index(role: MoveRole) -> u32 {
    match role {
        MoveRole::Cut => 0,
        MoveRole::Rapid => 1,
        MoveRole::Plunge => 2,
        MoveRole::Retract => 3,
        MoveRole::Lead => 4,
        MoveRole::Ramp => 5,
        MoveRole::Transition => 6,
        MoveRole::Link => 7,
    }
}

/// An sRGB colour in linear light, for shading on the GPU.
pub fn linear(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| {
        let s = f32::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// An sRGB colour for egui widgets.
pub fn egui_color(c: [u8; 3]) -> eframe::egui::Color32 {
    eframe::egui::Color32::from_rgb(c[0], c[1], c[2])
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    /// The design system's own palette.
    const C: Palette = Palette::CAMCRAFT;

    const COLORS: &str = include_str!("../../design/system/tokens/colors.css");
    const TYPOGRAPHY: &str = include_str!("../../design/system/tokens/typography.css");
    const SPACING: &str = include_str!("../../design/system/tokens/spacing.css");
    const EFFECTS: &str = include_str!("../../design/system/tokens/effects.css");

    /// The palette is the design system's, read from the copied tokens rather
    /// than trusted to have been copied correctly.
    #[test]
    fn colours_match_the_design_system() {
        let hex = |c: [u8; 3]| format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
        for (token, value) in [
            ("--gray-0:", BG),
            ("--gray-1:", GRAY_1),
            ("--gray-2:", GRAY_2),
            ("--gray-3:", GRAY_3),
            ("--gray-4:", GRAY_4),
            ("--gray-5:", GRAY_5),
            ("--gray-6:", GRAY_6),
            ("--gray-7:", GRAY_7),
            ("--gray-8:", GRAY_8),
            ("--gray-9:", GRAY_9),
            ("--gray-10:", GRAY_10),
            ("--path-cut:", PATH_CUT),
            ("--path-rapid:", PATH_RAPID),
            ("--path-plunge:", PATH_PLUNGE),
            ("--path-lead:", PATH_LEAD),
            ("--amber-5:", AMBER_5),
            ("--amber-6:", AMBER_6),
            ("--amber-7:", AMBER_7),
            ("--amber-3:", AMBER_3),
            ("--ok:", OK),
            ("--warn:", WARN),
            ("--err:", ERR),
        ] {
            let want = format!("{token}{}", hex(value));
            assert!(COLORS.contains(&want), "colors.css has no {want}");
        }
    }

    /// The surfaces, borders and text are the tokens the system names for them.
    #[test]
    fn semantic_colours_are_the_ones_the_system_names() {
        for (alias, gray, ours, theirs) in [
            ("--surface-1", "--gray-1", C.surface_1, GRAY_1),
            ("--surface-2", "--gray-2", C.surface_2, GRAY_2),
            ("--surface-3", "--gray-3", C.surface_3, GRAY_3),
            ("--surface-raised", "--gray-4", C.surface_raised, GRAY_4),
            ("--border", "--gray-4", C.border, GRAY_4),
            ("--border-strong", "--gray-5", C.border_strong, GRAY_5),
            ("--text-1", "--gray-9", C.text_1, GRAY_9),
            ("--text-2", "--gray-8", C.text_2, GRAY_8),
            ("--text-3", "--gray-7", C.text_3, GRAY_7),
            ("--text-4", "--gray-6", C.text_4, GRAY_6),
            ("--accent", "--amber-5", C.accent, AMBER_5),
            ("--accent-hover", "--amber-3", C.accent_hover, AMBER_3),
            ("--accent-press", "--amber-6", C.accent_press, AMBER_6),
        ] {
            let want = format!("{alias}:var({gray})");
            assert!(COLORS.contains(&want), "colors.css has no {want}");
            assert_eq!(ours, theirs, "{alias}");
        }
    }

    /// The tints and overlays are the system's colours at the system's opacities.
    #[test]
    fn tints_match_the_design_system() {
        for (token, tint, css) in [
            ("--accent-subtle:", C.accent_subtle(), COLORS),
            ("--selection:", C.selection(), COLORS),
            ("--hover-overlay:", C.hover_overlay(), COLORS),
            ("--press-overlay:", C.press_overlay(), COLORS),
            ("--err-subtle:", C.err_subtle(), COLORS),
            ("--grid-line:", C.grid_line(), EFFECTS),
            ("--grid-line-major:", C.grid_line_major(), EFFECTS),
        ] {
            let [r, g, b] = tint.rgb;
            let alpha = format!("{:.2}", tint.alpha);
            let want = format!("{token}rgba({r},{g},{b},{})", &alpha[1..]);
            assert!(css.contains(&want), "the tokens have no {want}");
        }
    }

    /// The type scale is the design system's too.
    #[test]
    fn type_sizes_match_the_design_system() {
        for (token, size) in [
            ("--text-xs:", TEXT_XS),
            ("--text-sm:", TEXT_SM),
            ("--text-base:", TEXT_BASE),
            ("--text-md:", TEXT_MD),
            ("--text-lg:", TEXT_LG),
        ] {
            let want = format!("{token}{size}px");
            assert!(TYPOGRAPHY.contains(&want), "typography.css has no {want}");
        }
        let want = format!("--tracking-wide:{TRACKING_WIDE}em");
        assert!(TYPOGRAPHY.contains(&want), "typography.css has no {want}");
    }

    /// So are the spacing, the control heights, the layout widths and the radii.
    #[test]
    fn spacing_and_radii_match_the_design_system() {
        for (token, px, css) in [
            ("--space-1:", SPACE_1, SPACING),
            ("--space-2:", SPACE_2, SPACING),
            ("--space-3:", SPACE_3, SPACING),
            ("--space-4:", SPACE_4, SPACING),
            ("--space-5:", SPACE_5, SPACING),
            ("--space-6:", SPACE_6, SPACING),
            ("--control-sm:", CONTROL_SM, SPACING),
            ("--control-md:", CONTROL_MD, SPACING),
            ("--sidebar:", SIDEBAR, SPACING),
            ("--panel:", PANEL, SPACING),
            ("--grid-size:", GRID_SIZE, EFFECTS),
            ("--radius-sm:", f32::from(RADIUS_SM), EFFECTS),
            ("--radius-lg:", f32::from(RADIUS_LG), EFFECTS),
        ] {
            let want = format!("{token}{px}px");
            assert!(css.contains(&want), "the tokens have no {want}");
        }
    }

    /// A tint laid over a colour lands between the two, by its opacity.
    #[test]
    fn a_tint_over_a_colour_blends_by_its_opacity() {
        assert_eq!(C.hover_overlay().over([0, 0, 0]), [13, 13, 13]);
        assert_eq!(C.selection().over(AMBER_5), AMBER_5);
        assert_eq!(C.selection().color().a(), 64);
    }

    /// Applied, every text style takes its size from the scale, and the caption
    /// style exists for the labels that used to fix their own size.
    #[test]
    fn applying_sets_every_text_style() {
        use eframe::egui::{Context, TextStyle, Theme};
        let ctx = Context::default();
        apply(&ctx);
        for theme in [Theme::Dark, Theme::Light] {
            let style = ctx.style_of(theme);
            assert_eq!(font(&style, TextStyle::Body).size, TEXT_BASE);
            assert_eq!(font(&style, TextStyle::Button).size, TEXT_BASE);
            assert_eq!(font(&style, TextStyle::Heading).size, TEXT_MD);
            assert_eq!(font(&style, TextStyle::Small).size, TEXT_SM);
            assert_eq!(caption(&style).size, TEXT_XS);
        }
    }

    /// Applied, the system's surfaces and amber selection hold in both of egui's
    /// themes: the system has one, so an OS set to light does not undo it.
    #[test]
    fn applying_sets_the_look_in_every_theme() {
        use eframe::egui::{Context, Theme};
        let ctx = Context::default();
        apply(&ctx);
        for theme in [Theme::Dark, Theme::Light] {
            let v = &ctx.style_of(theme).visuals;
            assert_eq!(v.panel_fill, egui_color(C.surface_1));
            assert_eq!(v.window_fill, egui_color(C.surface_2));
            assert_eq!(v.selection.bg_fill, C.selection().color());
            assert_eq!(v.widgets.inactive.corner_radius.nw, RADIUS_SM);
            assert_eq!(v.window_corner_radius.nw, RADIUS_LG);
        }
    }

    /// Before the theme is applied, looking a style up falls back to the scale
    /// instead of panicking, as egui's own lookup would.
    #[test]
    fn a_missing_style_falls_back_to_the_scale() {
        let bare = eframe::egui::Style::default();
        assert_eq!(caption(&bare).size, TEXT_XS);
    }

    #[test]
    fn every_role_has_its_own_bit() {
        for (i, role) in ROLES.iter().enumerate() {
            assert_eq!(role_index(*role) as usize, i);
        }
    }

    #[test]
    fn linear_light_endpoints() {
        assert_eq!(linear([0, 0, 0]), [0.0; 3]);
        assert!((linear([255, 255, 255])[0] - 1.0).abs() < 1e-6);
        // Mid-grey sRGB is about a fifth of the light.
        assert!((linear([128, 128, 128])[0] - 0.2158).abs() < 1e-3);
    }
}
