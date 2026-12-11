//! How strongly one colour stands out from another, as the web's contrast
//! guidelines measure it, and a colour moved as little as it must be to
//! stand out enough: what keeps a control's look legible in every palette,
//! the design system's and each theme's.

use crate::ui::theme::Palette;

/// The least contrast a part of a control that must be seen has with what
/// is behind it: the web's least for it (WCAG 2.2, 1.4.11).
pub const SEEN: f64 = 3.0;

/// The least contrast words have with what is behind them: the web's least
/// for ordinary text (WCAG 2.2, 1.4.3).
pub const READ: f64 = 4.5;

/// The relative luminance of `c`, as the web's contrast guidelines define it.
pub fn luminance(c: [u8; 3]) -> f64 {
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
pub fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// `t` of the way from `a` to `b`.
pub fn mix(a: [u8; 3], b: [u8; 3], t: f64) -> [u8; 3] {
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

/// `c`, or as little of the way from it to the palette's text as gives it
/// `least` contrast with each of `behind`.
pub fn standing_out(c: [u8; 3], p: &Palette, least: f64, behind: &[[u8; 3]]) -> [u8; 3] {
    let enough = |c: [u8; 3]| behind.iter().all(|b| contrast(c, *b) >= least);
    (0..=20)
        .map(|k| mix(c, p.text_1, f64::from(k) / 20.0))
        .find(|m| enough(*m))
        .unwrap_or(p.text_1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Black on white is the most there is, and a colour on itself none.
    #[test]
    fn contrast_is_the_webs() {
        assert!((contrast([0; 3], [255; 3]) - 21.0).abs() < 1e-9);
        assert!((contrast([40, 80, 120], [40, 80, 120]) - 1.0).abs() < 1e-9);
    }
}
